use super::doc::*;
use super::layout::{self, Deco, Flow, Hit};
use eframe::egui::{self, Color32, Key, Rect, Sense, Stroke, pos2, vec2};
use std::collections::HashMap;
use std::sync::Arc;

pub const PT: f32 = 96.0 / 72.0;
const SEL: Color32 = Color32::from_rgba_premultiplied(66, 30, 8, 70);
const FIND: Color32 = Color32::from_rgba_premultiplied(120, 104, 20, 90);
const EMBER: Color32 = Color32::from_rgb(232, 112, 40);

#[derive(Default)]
pub struct Find {
    pub open: bool,
    pub replace: bool,
    pub needle: String,
    pub with: String,
    pub case: bool,
    pub focus: bool,
}

pub struct Editor {
    pub doc: Doc,
    pub caret: Pos,
    pub anchor: Pos,
    pub atom: Option<usize>,
    pub typing: Option<Style>,
    pub zoom: f32,
    pub find: Find,
    pub rev: u64,
    pub want_focus: bool,
    pub want_link: bool,
    undo: Vec<(Doc, Pos, Pos)>,
    redo: Vec<(Doc, Pos, Pos)>,
    last_kind: u8,
    last_time: f64,
    want_x: Option<f32>,
    reveal: bool,
    reveal_top: bool,
    view_h: f32,
    blink: f64,
    pub marks: Vec<(Pid, usize, usize)>,
    pub flow: Option<Flow>,
    tex: HashMap<usize, egui::TextureHandle>,
    clip: Option<(String, Vec<Block>)>,
    preedit: String,
    drag_sel: bool,
    resize: Option<(usize, f32, f32)>,
}

fn id() -> egui::Id {
    egui::Id::unique("scribe_page_editor")
}

impl Editor {
    pub fn new(doc: Doc) -> Editor {
        let c = doc.start();
        Editor {
            doc,
            caret: c,
            anchor: c,
            atom: None,
            typing: None,
            zoom: 1.0,
            find: Find::default(),
            rev: 0,
            want_focus: false,
            want_link: false,
            undo: vec![],
            redo: vec![],
            last_kind: 0,
            last_time: 0.0,
            want_x: None,
            reveal: false,
            reveal_top: false,
            view_h: 600.0,
            blink: 0.0,
            marks: vec![],
            flow: None,
            tex: HashMap::new(),
            clip: None,
            preedit: String::new(),
            drag_sel: false,
            resize: None,
        }
    }
    pub fn set_doc(&mut self, mut d: Doc) {
        d.normalize();
        self.doc = d;
        self.undo.clear();
        self.redo.clear();
        let c = self.doc.start();
        self.caret = c;
        self.anchor = c;
        self.atom = None;
        self.typing = None;
        self.rev += 1;
        self.flow = None;
    }
    pub fn sel(&self) -> (Pos, Pos) {
        if self.anchor <= self.caret { (self.anchor, self.caret) } else { (self.caret, self.anchor) }
    }
    pub fn has_sel(&self) -> bool {
        self.anchor != self.caret
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    fn now(ctx: &egui::Context) -> f64 {
        ctx.input(|i| i.time)
    }
    pub fn checkpoint(&mut self, kind: u8, t: f64) {
        if kind == 0 || kind != self.last_kind || t - self.last_time > 1.5 {
            self.undo.push((self.doc.clone(), self.caret, self.anchor));
            if self.undo.len() > 300 {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.last_kind = kind;
        self.last_time = t;
    }
    fn changed(&mut self) {
        self.doc.normalize();
        self.caret = self.doc.clamp(self.caret);
        self.anchor = self.doc.clamp(self.anchor);
        self.rev += 1;
        self.reveal = true;
        self.blink = 0.0;
    }
    pub fn undo(&mut self) {
        if let Some((d, c, a)) = self.undo.pop() {
            self.redo.push((std::mem::replace(&mut self.doc, d), self.caret, self.anchor));
            self.caret = c;
            self.anchor = a;
            self.atom = None;
            self.last_kind = 0;
            self.changed();
        }
    }
    pub fn redo(&mut self) {
        if let Some((d, c, a)) = self.redo.pop() {
            self.undo.push((std::mem::replace(&mut self.doc, d), self.caret, self.anchor));
            self.caret = c;
            self.anchor = a;
            self.atom = None;
            self.last_kind = 0;
            self.changed();
        }
    }
    pub fn edit(&mut self, f: impl FnOnce(&mut Self)) {
        self.checkpoint(0, self.last_time + 10.0);
        f(self);
        self.changed();
        self.want_focus = true;
    }

    fn move_to(&mut self, p: Pos, extend: bool) {
        self.caret = p;
        if !extend {
            self.anchor = p;
        }
        self.clamp_sel();
        self.atom = None;
        self.typing = None;
        self.last_kind = 0;
        self.reveal = true;
        self.blink = 0.0;
    }
    fn clamp_sel(&mut self) {
        let (a, c) = (self.anchor, self.caret);
        if a.p.cell.is_some() && (c.p.block != a.p.block || c.p.cell.is_none()) {
            self.caret = Pos { p: a.p, off: if c > a { self.doc.len_of(a.p) } else { 0 } };
        } else if a.p.cell.is_none() && c.p.cell.is_some() {
            let b = c.p.block;
            self.caret = if c > a {
                Pos::new(b + 1, 0)
            } else if b > 0 && self.doc.is_para(b - 1) {
                Pos::new(b - 1, self.doc.len_of(Pid::top(b - 1)))
            } else {
                Pos::new(b + 1, 0)
            };
            self.caret = self.doc.clamp(self.caret);
        }
    }
    pub fn select_all(&mut self) {
        if self.caret.p.cell.is_some() && !(self.anchor.off == 0 && self.caret.off == self.doc.len_of(self.caret.p)) {
            self.anchor = Pos { p: self.caret.p, off: 0 };
            self.caret.off = self.doc.len_of(self.caret.p);
        } else {
            self.anchor = self.doc.start();
            self.caret = self.doc.end();
        }
        self.atom = None;
    }

    pub fn cur_style(&self) -> Style {
        if let Some(t) = &self.typing {
            return t.clone();
        }
        let (a, b) = self.sel();
        let p = self.doc.para(a.p);
        if a != b && a.p == b.p || a != b {
            return p.map(|p| p.style_at((a.off + 1).min(p.len()))).unwrap_or_default();
        }
        p.map(|p| p.style_at(a.off)).unwrap_or_default()
    }
    pub fn cur_para(&self) -> Para {
        self.doc.para(self.caret.p).map(|p| p.props()).unwrap_or_default()
    }
    pub fn is_on(&self, get: fn(&Style) -> bool) -> bool {
        if self.has_sel() {
            let (a, b) = self.sel();
            self.doc.all(a, b, &|s| get(s))
        } else {
            get(&self.cur_style())
        }
    }
    pub fn style(&mut self, f: impl Fn(&mut Style)) {
        if !self.has_sel() {
            let mut s = self.cur_style();
            f(&mut s);
            self.typing = Some(s);
            self.want_focus = true;
            return;
        }
        let (a, b) = self.sel();
        self.edit(|e| e.doc.format(a, b, &f));
    }
    pub fn toggle(&mut self, get: fn(&Style) -> bool, set: fn(&mut Style, bool)) {
        let on = !self.is_on(get);
        self.style(move |s| set(s, on));
    }
    pub fn clear_format(&mut self) {
        self.style(|s| *s = Style::default());
        self.para(|p| {
            p.align = Align::Left;
            p.spacing = 0.0;
            p.indent = 0.0;
            p.first = 0.0;
            p.before = None;
            p.after = None;
            if p.kind != Kind::Code {
                p.kind = Kind::Body;
            }
        });
    }
    pub fn para(&mut self, f: impl Fn(&mut Para)) {
        let (a, b) = self.sel();
        self.edit(|e| e.doc.set_paras(a, b, &f));
    }
    pub fn set_kind(&mut self, k: Kind) {
        self.para(|p| {
            p.kind = k;
            if k != Kind::Body {
                p.list = None;
            }
        });
    }
    pub fn toggle_list(&mut self, k: ListKind) {
        let (a, b) = self.sel();
        let all = self.doc.paras_in(a, b).iter().all(|id| self.doc.para(*id).is_some_and(|p| p.list == Some(k)));
        self.para(|p| {
            p.list = if all { None } else { Some(k) };
            if !all && p.kind.level() > 0 {
                p.kind = Kind::Body;
            }
        });
    }
    pub fn indent(&mut self, d: i32) {
        self.para(|p| {
            if p.list.is_some() {
                p.level = (p.level as i32 + d).clamp(0, 8) as u8;
            } else {
                p.indent = (p.indent + 36.0 * d as f32).clamp(0.0, 288.0);
            }
        });
    }
    pub fn size_step(&mut self, d: i32) {
        const SIZES: [f32; 16] = [6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 36.0, 48.0, 72.0];
        let cur = self.cur_style().size.unwrap_or(layout::base(self.cur_para().kind).size);
        let n = if d > 0 {
            SIZES.iter().copied().find(|s| *s > cur + 0.01).unwrap_or(cur + 12.0)
        } else {
            SIZES.iter().rev().copied().find(|s| *s < cur - 0.01).unwrap_or((cur - 1.0).max(4.0))
        };
        self.style(move |s| s.size = Some(n));
    }

    pub fn insert_block(&mut self, b: Block) {
        let at = self.del_sel_pos();
        self.edit(|e| {
            let c = e.doc.insert_block(at, b);
            e.caret = c;
            e.anchor = c;
        });
    }
    fn del_sel_pos(&mut self) -> Pos {
        if self.has_sel() {
            let (a, b) = self.sel();
            self.checkpoint(0, self.last_time + 10.0);
            let c = self.doc.delete(a, b);
            self.doc.normalize();
            self.caret = c;
            self.anchor = c;
            c
        } else {
            self.caret
        }
    }
    pub fn insert_table(&mut self, rows: usize, cols: usize) {
        let mut t = Table::new(rows, cols);
        t.header = rows > 1;
        self.insert_block(Block::Table(t));
    }
    pub fn insert_image(&mut self, data: Vec<u8>) -> bool {
        let data = crate::imgfmt::web_bytes(data);
        let Ok(img) = crate::imgfmt::load(&data) else { return false };
        let cw = self.doc.page.content_w();
        let (w, h) = (img.width() as f32 * 0.75, img.height() as f32 * 0.75);
        let k = (cw / w).min(1.0);
        self.insert_block(Block::Image(Image { data: Arc::new(data), w: w * k, h: h * k, align: Align::Center, alt: String::new() }));
        true
    }
    pub fn page_break(&mut self) {
        let at = self.del_sel_pos();
        self.edit(|e| {
            let at = if at.p.cell.is_some() { Pos::new(at.p.block + 1, 0) } else { at };
            let n = e.doc.split(at);
            if let Some(p) = e.doc.para_mut(n.p) {
                p.page_break = true;
            }
            e.caret = n;
            e.anchor = n;
        });
    }
    pub fn set_link(&mut self, text: &str, url: &str) {
        let url = url.trim().to_string();
        if self.has_sel() {
            let u = (!url.is_empty()).then_some(url);
            self.style(move |s| s.link = u.clone());
            return;
        }
        if url.is_empty() {
            return;
        }
        let t = if text.trim().is_empty() { url.clone() } else { text.to_string() };
        let mut st = self.cur_style();
        st.link = Some(url);
        self.edit(|e| {
            let c = e.doc.insert_text(e.caret, &t, &st);
            e.caret = c;
            e.anchor = c;
        });
    }
    pub fn link_at_caret(&self) -> Option<String> {
        self.doc
            .para(self.caret.p)
            .and_then(|p| p.style_at((self.caret.off + 1).min(p.len())).link.or_else(|| p.style_at(self.caret.off).link))
    }

    fn type_text(&mut self, t: &str, now: f64) {
        if t.is_empty() {
            return;
        }
        if let Some(b) = self.atom.take() {
            self.caret = self.doc.clamp(Pos::new(b + 1, 0));
            self.anchor = self.caret;
        }
        let st = self.typing.clone().unwrap_or_else(|| {
            let (a, _) = self.sel();
            self.doc.para(a.p).map(|p| p.style_at(a.off)).unwrap_or_default()
        });
        self.checkpoint(1, now);
        if self.has_sel() {
            let (a, b) = self.sel();
            let c = self.doc.delete(a, b);
            self.caret = c;
            self.anchor = c;
        }
        let c = self.doc.insert_text(self.caret, t, &st);
        self.caret = c;
        self.anchor = c;
        if t == " " {
            self.autoformat();
        }
        self.changed();
    }
    pub fn select(&mut self, at: Pid, from: usize, to: usize) {
        self.atom = None;
        self.anchor = self.doc.clamp(Pos { p: at, off: from });
        self.caret = self.doc.clamp(Pos { p: at, off: to });
        self.typing = None;
        self.reveal = true;
        self.want_focus = true;
    }
    pub fn replace_range(&mut self, at: Pid, from: usize, to: usize, text: &str) {
        self.select(at, from, to);
        self.last_kind = 0;
        if text.is_empty() {
            let (a, b) = self.sel();
            self.checkpoint(0, self.last_time + 10.0);
            let c = self.doc.delete(a, b);
            self.caret = c;
            self.anchor = c;
            self.changed();
        } else {
            self.type_text(text, self.last_time + 10.0);
        }
        self.last_kind = 0;
    }
    pub fn insert_text(&mut self, text: &str) {
        self.last_kind = 0;
        self.type_text(text, self.last_time + 10.0);
        self.last_kind = 0;
        self.want_focus = true;
    }
    pub fn cut_selection(&mut self, ctx: &egui::Context) {
        if !self.has_sel() {
            return;
        }
        self.copy(ctx);
        let (a, b) = self.sel();
        if a.p == b.p {
            self.replace_range(a.p, a.off, b.off, "");
        } else {
            self.checkpoint(0, self.last_time + 10.0);
            let c = self.doc.delete(a, b);
            self.caret = c;
            self.anchor = c;
            self.changed();
        }
    }
    fn autoformat(&mut self) {
        let Some(p) = self.doc.para(self.caret.p) else { return };
        if self.caret.p.cell.is_some() || p.list.is_some() || p.kind != Kind::Body {
            return;
        }
        let t = p.text();
        let head: String = t.chars().take(self.caret.off).collect();
        let change: Option<Box<dyn Fn(&mut Para)>> = match head.as_str() {
            "- " | "* " => Some(Box::new(|p| p.list = Some(ListKind::Bullet))),
            "1. " | "1) " => Some(Box::new(|p| p.list = Some(ListKind::Number))),
            "[] " | "[ ] " => Some(Box::new(|p| p.list = Some(ListKind::Check))),
            "# " => Some(Box::new(|p| p.kind = Kind::H1)),
            "## " => Some(Box::new(|p| p.kind = Kind::H2)),
            "### " => Some(Box::new(|p| p.kind = Kind::H3)),
            "> " => Some(Box::new(|p| p.kind = Kind::Quote)),
            _ => None,
        };
        if let Some(f) = change {
            let n = self.caret.off;
            self.undo.push((self.doc.clone(), self.caret, self.anchor));
            if let Some(p) = self.doc.para_mut(self.caret.p) {
                p.delete(0, n);
                f(p);
            }
            self.caret.off = 0;
            self.anchor = self.caret;
            self.last_kind = 0;
        }
    }
    fn enter(&mut self, now: f64) {
        if let Some(b) = self.atom.take() {
            self.caret = self.doc.clamp(Pos::new(b + 1, 0));
            self.anchor = self.caret;
            return;
        }
        self.checkpoint(0, now);
        if self.has_sel() {
            let (a, b) = self.sel();
            let c = self.doc.delete(a, b);
            self.caret = c;
        }
        if let Some(p) = self.doc.para_mut(self.caret.p)
            && self.caret.p.cell.is_none()
            && p.is_empty()
            && p.list.is_some()
        {
            if p.level > 0 {
                p.level -= 1;
            } else {
                p.list = None;
            }
        } else {
            let st = self.typing.clone();
            let c = self.doc.split(self.caret);
            self.caret = c;
            self.typing = st;
        }
        self.anchor = self.caret;
        self.changed();
    }
    fn backspace(&mut self, word: bool, now: f64) {
        if let Some(b) = self.atom.take() {
            self.checkpoint(0, now);
            let c = self.doc.remove_block(b);
            self.caret = c;
            self.anchor = c;
            self.changed();
            return;
        }
        if self.has_sel() {
            self.checkpoint(2, now);
            let (a, b) = self.sel();
            let c = self.doc.delete(a, b);
            self.caret = c;
            self.anchor = c;
            self.changed();
            return;
        }
        let c = self.caret;
        if c.off == 0 {
            self.checkpoint(0, now);
            match self.doc.join_back(c.p) {
                Join::Moved(p) => {
                    self.caret = p;
                    self.anchor = p;
                    self.changed();
                }
                Join::Atom(b) => {
                    self.undo.pop();
                    self.atom = Some(b);
                }
                Join::Nothing => {
                    self.undo.pop();
                }
            }
            return;
        }
        let from = if word {
            self.doc.para(c.p).map_or(0, |p| {
                let (a, _) = p.word_at(c.off - 1);
                let (a2, _) = if a == c.off - 1 && a > 0 && p.text().chars().nth(a).is_some_and(char::is_whitespace) {
                    p.word_at(a - 1)
                } else {
                    (a, 0)
                };
                a2.min(a)
            })
        } else {
            c.off - 1
        };
        self.checkpoint(2, now);
        self.doc.delete(Pos { p: c.p, off: from }, c);
        self.caret.off = from;
        self.anchor = self.caret;
        self.changed();
    }
    fn delete(&mut self, word: bool, now: f64) {
        if self.atom.is_some() || self.has_sel() {
            return self.backspace(false, now);
        }
        let c = self.caret;
        let n = self.doc.len_of(c.p);
        if c.off >= n {
            self.checkpoint(0, now);
            match self.doc.join_forward(c.p) {
                Join::Moved(_) => self.changed(),
                Join::Atom(b) => {
                    self.undo.pop();
                    self.atom = Some(b);
                }
                Join::Nothing => {
                    self.undo.pop();
                }
            }
            return;
        }
        let to = if word { self.doc.para(c.p).map_or(n, |p| p.word_at(c.off).1.max(c.off + 1)) } else { c.off + 1 };
        self.checkpoint(2, now);
        self.doc.delete(c, Pos { p: c.p, off: to });
        self.changed();
    }
    pub fn copy(&mut self, ctx: &egui::Context) {
        if !self.has_sel() {
            return;
        }
        let (a, b) = self.sel();
        let t = self.doc.plain(a, b);
        self.clip = Some((t.clone(), self.doc.copy(a, b)));
        ctx.copy_text(t);
    }
    fn paste(&mut self, t: &str, now: f64) {
        let t = t.replace("\r\n", "\n");
        let rich = self.clip.as_ref().filter(|c| c.0 == t).map(|c| c.1.clone());
        self.checkpoint(0, now);
        if self.has_sel() {
            let (a, b) = self.sel();
            let c = self.doc.delete(a, b);
            self.caret = c;
        }
        let st = self.typing.clone().unwrap_or_else(|| self.doc.para(self.caret.p).map(|p| p.style_at(self.caret.off)).unwrap_or_default());
        self.caret = match rich {
            Some(blocks) => self.doc.insert_blocks(self.caret, blocks),
            None => self.doc.insert_text(self.caret, &t, &st),
        };
        self.anchor = self.caret;
        self.changed();
    }

    pub fn matches(&self) -> Vec<(Pid, usize, usize)> {
        if self.find.open { self.doc.find_all(&self.find.needle, self.find.case) } else { vec![] }
    }
    pub fn find_next(&mut self, back: bool) -> bool {
        let m = self.matches();
        if m.is_empty() {
            return false;
        }
        let (a, b) = self.sel();
        let key = |x: &(Pid, usize, usize)| Pos { p: x.0, off: x.1 };
        let hit = if back {
            m.iter().rev().find(|x| key(x) < a).or(m.last())
        } else {
            m.iter().find(|x| key(x) > a || (key(x) == a && a == b)).or(m.first())
        };
        if let Some(&(p, s, e)) = hit {
            self.anchor = Pos { p, off: s };
            self.caret = Pos { p, off: e };
            self.reveal = true;
            self.atom = None;
        }
        true
    }
    pub fn replace_one(&mut self) {
        let (a, b) = self.sel();
        if a.p == b.p && self.matches().iter().any(|m| m.0 == a.p && m.1 == a.off && m.2 == b.off) {
            let w = self.find.with.clone();
            self.edit(|e| {
                let st = e.doc.para(a.p).map(|p| p.style_at(a.off + 1)).unwrap_or_default();
                let c = e.doc.delete(a, b);
                let c = e.doc.insert_text(c, &w, &st);
                e.caret = c;
                e.anchor = c;
            });
        }
        self.find_next(false);
    }
    pub fn replace_all(&mut self) -> usize {
        let m = self.matches();
        let n = m.len();
        if n == 0 {
            return 0;
        }
        let w = self.find.with.clone();
        self.edit(|e| {
            for (p, s, t) in m.into_iter().rev() {
                let st = e.doc.para(p).map(|q| q.style_at(s + 1)).unwrap_or_default();
                let c = e.doc.delete(Pos { p, off: s }, Pos { p, off: t });
                e.doc.insert_text(c, &w.replace('\n', " "), &st);
            }
        });
        n
    }
    pub fn jump_to(&mut self, block: usize) {
        let p = self.doc.clamp(Pos::new(block, 0));
        self.caret = p;
        self.anchor = p;
        self.atom = None;
        self.reveal = true;
        self.reveal_top = true;
        self.want_focus = true;
    }

    fn on_key(&mut self, ctx: &egui::Context, key: Key, m: egui::Modifiers, now: f64) {
        let cmd = m.command;
        let flow = self.flow.take();
        let order = |f: &Option<Flow>| f.as_ref().map(|f| f.order.clone()).unwrap_or_default();
        let neighbour = |e: &Self, d: i64| -> Option<Pos> {
            let o = order(&flow);
            let i = o.iter().position(|p| *p == e.caret.p)? as i64 + d;
            let id = *o.get(usize::try_from(i).ok()?)?;
            Some(Pos { p: id, off: if d < 0 { e.doc.len_of(id) } else { 0 } })
        };
        if self.atom.is_some() && matches!(key, Key::ArrowLeft | Key::ArrowUp | Key::ArrowRight | Key::ArrowDown | Key::Escape) {
            let b = self.atom.take().unwrap_or(0);
            let p = if matches!(key, Key::ArrowLeft | Key::ArrowUp) && b > 0 && self.doc.is_para(b - 1) {
                Pos::new(b - 1, self.doc.len_of(Pid::top(b - 1)))
            } else {
                self.doc.clamp(Pos::new(b + 1, 0))
            };
            self.move_to(p, false);
            self.flow = flow;
            return;
        }
        match key {
            Key::ArrowLeft | Key::ArrowRight => {
                let right = key == Key::ArrowRight;
                self.want_x = None;
                if self.has_sel() && !m.shift {
                    let (a, b) = self.sel();
                    self.move_to(if right { b } else { a }, false);
                } else {
                    let c = self.caret;
                    let n = self.doc.len_of(c.p);
                    let p = if right && c.off >= n {
                        neighbour(self, 1).unwrap_or(c)
                    } else if !right && c.off == 0 {
                        neighbour(self, -1).unwrap_or(c)
                    } else if cmd {
                        let para = self.doc.para(c.p).cloned().unwrap_or_default();
                        if right {
                            let (_, e) = para.word_at(c.off);
                            let e = if e == c.off { c.off + 1 } else { e };
                            let t: Vec<char> = para.text().chars().collect();
                            let mut e = e.min(n);
                            while e < n && t[e].is_whitespace() {
                                e += 1;
                            }
                            Pos { off: e, ..c }
                        } else {
                            let t: Vec<char> = para.text().chars().collect();
                            let mut s = c.off;
                            while s > 0 && t[s - 1].is_whitespace() {
                                s -= 1;
                            }
                            let (a, _) = para.word_at(s.saturating_sub(1));
                            Pos { off: if s == 0 { 0 } else { a }, ..c }
                        }
                    } else {
                        Pos { off: if right { c.off + 1 } else { c.off - 1 }, ..c }
                    };
                    self.move_to(p, m.shift);
                }
            }
            Key::ArrowUp | Key::ArrowDown | Key::PageUp | Key::PageDown => {
                let dir = if matches!(key, Key::ArrowUp | Key::PageUp) { -1 } else { 1 };
                if let Some(f) = &flow {
                    let cr = f.caret(self.caret);
                    let x = self.want_x.or(cr.map(|r| r.center().x)).unwrap_or(0.0);
                    let p = if matches!(key, Key::PageUp | Key::PageDown) {
                        cr.and_then(|r| f.hit(pos2(x, r.center().y + dir as f32 * self.view_h * 0.9)))
                            .and_then(|h| if let Hit::Text(p) = h { Some(p) } else { None })
                    } else {
                        f.vertical(self.caret, dir, x)
                    };
                    if let Some(p) = p {
                        self.move_to(p, m.shift);
                    }
                    self.want_x = Some(x);
                }
            }
            Key::Home | Key::End => {
                let end = key == Key::End;
                self.want_x = None;
                let p = if cmd {
                    if end { self.doc.end() } else { self.doc.start() }
                } else {
                    Pos {
                        off: flow.as_ref().map_or(if end { self.doc.len_of(self.caret.p) } else { 0 }, |f| f.line_edge(self.caret, end)),
                        ..self.caret
                    }
                };
                self.move_to(p, m.shift);
            }
            Key::Backspace => self.backspace(cmd, now),
            Key::Delete => self.delete(cmd, now),
            Key::Enter => {
                if cmd {
                    self.page_break();
                } else if m.shift {
                    self.type_text("\n", now);
                } else {
                    self.enter(now);
                }
            }
            Key::Tab => {
                let in_list = self.doc.para(self.caret.p).is_some_and(|p| p.list.is_some());
                if let Some((r, c)) = self.caret.p.cell {
                    let Some(Block::Table(t)) = self.doc.blocks.get(self.caret.p.block) else { return self.flow = flow };
                    let cols = t.cols();
                    let rows = t.rows.len();
                    let i = r * cols + c;
                    let j = if m.shift { i.checked_sub(1) } else { Some(i + 1) };
                    match j {
                        Some(j) if j < rows * cols => {
                            let id = Pid { block: self.caret.p.block, cell: Some((j / cols, j % cols)) };
                            let n = self.doc.len_of(id);
                            self.anchor = Pos { p: id, off: 0 };
                            self.caret = Pos { p: id, off: n };
                            self.reveal = true;
                        }
                        Some(_) => {
                            let b = self.caret.p.block;
                            self.edit(|e| {
                                if let Some(Block::Table(t)) = e.doc.blocks.get_mut(b) {
                                    t.rows.push(vec![Para::default(); cols]);
                                    e.caret = Pos { p: Pid { block: b, cell: Some((rows, 0)) }, off: 0 };
                                    e.anchor = e.caret;
                                }
                            });
                        }
                        None => {}
                    }
                } else if in_list || (self.has_sel() && self.caret.p != self.anchor.p) {
                    self.indent(if m.shift { -1 } else { 1 });
                } else if !m.shift {
                    let code = self.doc.para(self.caret.p).is_some_and(|p| p.kind == Kind::Code);
                    self.type_text(if code { "    " } else { "\t" }, now);
                }
            }
            Key::Escape => {
                if self.has_sel() {
                    self.anchor = self.caret;
                } else if self.find.open {
                    self.find.open = false;
                }
            }
            _ if cmd => {
                let alt = m.alt;
                let sh = m.shift;
                match key {
                    Key::B => self.toggle(|s| s.bold, |s, v| s.bold = v),
                    Key::I => self.toggle(|s| s.italic, |s, v| s.italic = v),
                    Key::U => self.toggle(|s| s.underline, |s, v| s.underline = v),
                    Key::X if sh => self.toggle(|s| s.strike, |s, v| s.strike = v),
                    Key::Z => {
                        if sh {
                            self.redo()
                        } else {
                            self.undo()
                        }
                    }
                    Key::Y => self.redo(),
                    Key::A => self.select_all(),
                    Key::K => self.want_link = true,
                    Key::F => {
                        self.find.open = true;
                        self.find.replace = false;
                        self.find.focus = true;
                        if self.has_sel() {
                            let (a, b) = self.sel();
                            if a.p == b.p {
                                self.find.needle = self.doc.plain(a, b);
                            }
                        }
                    }
                    Key::H => {
                        self.find.open = true;
                        self.find.replace = true;
                        self.find.focus = true;
                    }
                    Key::Period => self.style(|s| s.script = if s.script == 1 { 0 } else { 1 }),
                    Key::Comma => self.style(|s| s.script = if s.script == -1 { 0 } else { -1 }),
                    Key::Backslash => self.clear_format(),
                    Key::OpenBracket => self.indent(-1),
                    Key::CloseBracket => self.indent(1),
                    Key::Num0 if alt => self.set_kind(Kind::Body),
                    Key::Num1 if alt => self.set_kind(Kind::H1),
                    Key::Num2 if alt => self.set_kind(Kind::H2),
                    Key::Num3 if alt => self.set_kind(Kind::H3),
                    Key::Num7 if sh => self.toggle_list(ListKind::Number),
                    Key::Num8 if sh => self.toggle_list(ListKind::Bullet),
                    Key::Num9 if sh => self.toggle_list(ListKind::Check),
                    Key::L if sh => self.para(|p| p.align = Align::Left),
                    Key::E if sh => self.para(|p| p.align = Align::Center),
                    Key::R if sh => self.para(|p| p.align = Align::Right),
                    Key::J if sh => self.para(|p| p.align = Align::Justify),
                    _ => {}
                }
            }
            _ => {}
        }
        let _ = ctx;
        if self.flow.is_none() {
            self.flow = flow;
        }
    }

    fn texture(&mut self, ctx: &egui::Context, data: &Arc<Vec<u8>>) -> Option<egui::TextureId> {
        let k = Arc::as_ptr(data) as usize;
        if !self.tex.contains_key(&k) {
            let img = crate::imgfmt::load(data).ok()?.to_rgba8();
            let (w, h) = img.dimensions();
            let t = ctx.load_texture(
                format!("scribe-img-{k}"),
                egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &img),
                egui::TextureOptions::LINEAR,
            );
            self.tex.insert(k, t);
        }
        self.tex.get(&k).map(|t| t.id())
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        layout::begin_frame(&ctx);
        let id = id();
        crate::tabs::keyboard_owner(id);
        if self.want_focus {
            ctx.memory_mut(|m| m.request_focus(id));
            self.want_focus = false;
        }
        if ui.rect_contains_pointer(ui.max_rect()) {
            let z = ui.input(|i| if i.modifiers.command { i.zoom_delta() } else { 1.0 });
            if z != 1.0 {
                self.zoom = (self.zoom * z).clamp(0.5, 3.0);
            }
        }
        let s = self.zoom * PT;
        egui::ScrollArea::both().id_salt("scribe_pages").auto_shrink([false, false]).show(ui, |ui| {
            let avail = ui.available_width();
            let (pw, _) = self.doc.page.size();
            let top = ui.cursor().min;
            let ox = ((avail - pw * s) * 0.5).max(16.0);
            let mut flow = layout::flow(&ctx, &self.doc, s, top + vec2(ox, 24.0), 20.0 * self.zoom.max(0.6));
            let size = vec2((pw * s + 32.0).max(avail), flow.size.y + 64.0);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let resp = ui.interact(rect, id, Sense::click_and_drag());
            let focused = resp.has_focus();
            self.view_h = ui.clip_rect().height();
            if focused {
                ctx.memory_mut(|m| {
                    m.set_focus_lock_filter(
                        id,
                        egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: false },
                    )
                });
            }
            let now = Self::now(&ctx);
            let before = (self.rev, self.caret, self.anchor);

            let pointer = ctx.input(|i| i.pointer.interact_pos());
            let mods = ctx.input(|i| i.modifiers);
            if let Some((b, w0, h0)) = self.resize {
                if ctx.input(|i| i.pointer.primary_down()) {
                    if let (Some(p), Some((_, r, _))) = (pointer, flow.atoms.iter().find(|a| a.0 == b)) {
                        let nw = ((p.x - r.min.x) / s).max(24.0);
                        if let Some(Block::Image(im)) = self.doc.blocks.get_mut(b) {
                            im.w = nw;
                            im.h = nw * h0 / w0.max(1.0);
                            self.rev += 1;
                        }
                    }
                } else {
                    self.resize = None;
                    self.doc.normalize();
                }
            } else if resp.is_pointer_button_down_on()
                && ctx.input(|i| i.pointer.primary_pressed())
                && let Some(p) = pointer
            {
                ctx.memory_mut(|m| m.request_focus(id));
                let handle = self
                    .atom
                    .and_then(|b| flow.atoms.iter().find(|a| a.0 == b))
                    .filter(|a| matches!(self.doc.blocks.get(a.0), Some(Block::Image(_))))
                    .map(|a| (a.0, a.1));
                if let Some((b, r)) = handle
                    && Rect::from_center_size(r.max, egui::Vec2::splat(16.0)).contains(p)
                {
                    if let Some(Block::Image(im)) = self.doc.blocks.get(b) {
                        let (w, h) = (im.w, im.h);
                        self.checkpoint(0, now);
                        self.resize = Some((b, w, h));
                    }
                } else {
                    match flow.hit(p) {
                        Some(Hit::Check(b)) => {
                            self.edit(|e| {
                                if let Some(Block::Para(q)) = e.doc.blocks.get_mut(b) {
                                    q.checked = !q.checked;
                                }
                            });
                        }
                        Some(Hit::Atom(b)) if !matches!(self.doc.blocks.get(b), Some(Block::Table(_))) => {
                            self.atom = Some(b);
                            self.anchor = self.caret;
                        }
                        Some(Hit::Text(pos)) => {
                            if mods.command
                                && let Some(url) = self.doc.para(pos.p).and_then(|q| q.style_at((pos.off + 1).min(q.len())).link)
                            {
                                ctx.open_url(egui::OpenUrl::new_tab(url));
                            }
                            self.move_to(pos, mods.shift);
                            self.reveal = false;
                            self.drag_sel = true;
                        }
                        _ => {}
                    }
                }
            }
            if self.drag_sel
                && resp.dragged()
                && let Some(p) = pointer
                && let Some(Hit::Text(pos)) = flow.hit(p)
            {
                self.caret = pos;
                self.clamp_sel();
                ui.scroll_to_rect(Rect::from_center_size(p, vec2(1.0, 30.0)), None);
            }
            if !ctx.input(|i| i.pointer.primary_down()) {
                self.drag_sel = false;
            }
            if resp.double_clicked()
                && let Some(para) = self.doc.para(self.caret.p)
            {
                let (a, b) = para.word_at(self.caret.off);
                self.anchor = Pos { off: a, ..self.caret };
                self.caret.off = b;
            }
            if resp.triple_clicked() {
                self.anchor = Pos { off: 0, ..self.caret };
                self.caret.off = self.doc.len_of(self.caret.p);
            }
            if resp.hovered() {
                ctx.set_cursor_icon(if self.resize.is_some() { egui::CursorIcon::ResizeNwSe } else { egui::CursorIcon::Text });
            }

            if focused {
                self.flow = Some(flow);
                for ev in ctx.input(|i| i.events.clone()) {
                    match ev {
                        egui::Event::Text(t) if !t.is_empty() && !mods.command => {
                            if t != "\n" && t != "\r" {
                                self.type_text(&t, now);
                            }
                        }
                        egui::Event::Ime(egui::ImeEvent::Commit(t)) => {
                            self.preedit.clear();
                            self.type_text(&t, now);
                        }
                        egui::Event::Ime(egui::ImeEvent::Preedit { text, .. }) => self.preedit = text,
                        egui::Event::Copy => self.copy(&ctx),
                        egui::Event::Cut => {
                            self.copy(&ctx);
                            if self.has_sel() {
                                self.backspace(false, now);
                            } else if let Some(b) = self.atom {
                                self.edit(|e| {
                                    let c = e.doc.remove_block(b);
                                    e.caret = c;
                                    e.anchor = c;
                                    e.atom = None;
                                });
                            }
                        }
                        egui::Event::Paste(t) => self.paste(&t, now),
                        egui::Event::Key { key, pressed: true, modifiers, .. } => self.on_key(&ctx, key, modifiers, now),
                        _ => {}
                    }
                }
                flow =
                    self.flow.take().unwrap_or_else(|| layout::flow(&ctx, &self.doc, s, top + vec2(ox, 24.0), 20.0 * self.zoom.max(0.6)));
                let o = egui::output::IMEOutput {
                    purpose: egui::IMEPurpose::Normal,
                    rect: resp.rect,
                    cursor_rect: flow.caret(self.caret).unwrap_or(resp.rect),
                    should_interrupt_composition: false,
                };
                ctx.output_mut(|out| out.ime = Some(o));
            }
            if (self.rev, self.caret, self.anchor) != before && self.rev != before.0 {
                flow = layout::flow(&ctx, &self.doc, s, top + vec2(ox, 24.0), 20.0 * self.zoom.max(0.6));
            }
            if self.reveal {
                if self.reveal_top {
                    if let Some(y) = flow.block_y.get(self.caret.p.block) {
                        ui.scroll_to_rect(Rect::from_min_size(pos2(rect.min.x, *y - 24.0), vec2(1.0, 24.0)), Some(egui::Align::TOP));
                    }
                } else if let Some(r) = flow.caret(self.caret) {
                    ui.scroll_to_rect(r.expand2(vec2(40.0, 30.0)), None);
                }
                self.reveal = false;
                self.reveal_top = false;
            }

            let painter = ui.painter().clone();
            let clip = ui.clip_rect();
            let mut sel = vec![];
            if self.has_sel() {
                let (a, b) = self.sel();
                flow.span_rects(&self.doc.spans(a, b), &mut sel);
            }
            let mut found = vec![];
            let m = self.matches();
            if !m.is_empty() {
                flow.span_rects(&m, &mut found);
            }
            let mut marked = vec![];
            if !self.marks.is_empty() {
                flow.span_rects(&self.marks, &mut marked);
            }
            for (pi, pr) in flow.pages.iter().enumerate() {
                if !pr.expand(20.0).intersects(clip) {
                    continue;
                }
                painter.rect_filled(pr.translate(vec2(0.0, 3.0)).expand(1.0), 2.0, Color32::from_black_alpha(90));
                painter.rect_filled(*pr, 1.0, layout::PAPER);
                for (_, d) in flow.decos.iter().filter(|d| d.0 == pi) {
                    if let Deco::Fill(r, c) = d {
                        painter.rect_filled(*r, 2.0, *c);
                    }
                }
                for (_, r) in found.iter().filter(|r| r.0 == pi) {
                    painter.rect_filled(*r, 1.0, FIND);
                }
                for (_, r) in sel.iter().filter(|r| r.0 == pi) {
                    painter.rect_filled(*r, 0.0, SEL);
                }
                for (_, d) in flow.decos.iter().filter(|d| d.0 == pi) {
                    match d {
                        Deco::Line(l, st) => {
                            painter.line_segment(*l, *st);
                        }
                        Deco::Frame(r, st) => {
                            painter.rect_stroke(*r, 0.0, *st, egui::StrokeKind::Middle);
                        }
                        Deco::Bullet(c, r, lvl, col) => match lvl % 3 {
                            0 => {
                                painter.circle_filled(*c, *r, *col);
                            }
                            1 => {
                                painter.circle_stroke(*c, *r * 0.9, Stroke::new(1.0, *col));
                            }
                            _ => {
                                painter.rect_filled(Rect::from_center_size(*c, egui::Vec2::splat(*r * 1.6)), 0.0, *col);
                            }
                        },
                        Deco::Label(p, g) => {
                            painter.galley(*p, g.clone(), layout::INK);
                        }
                        Deco::Check(r, on, _) => {
                            painter.rect_stroke(*r, 2.0, Stroke::new(1.2, layout::SOFT), egui::StrokeKind::Inside);
                            if *on {
                                painter.rect_filled(r.shrink(1.0), 2.0, EMBER);
                                let c = r.center();
                                let k = r.width() * 0.25;
                                painter.line(
                                    vec![c + vec2(-k * 1.1, 0.0), c + vec2(-k * 0.2, k * 0.9), c + vec2(k * 1.3, -k)],
                                    Stroke::new(1.6, Color32::WHITE),
                                );
                            }
                        }
                        Deco::Image(b, r) => {
                            if let Some(Block::Image(im)) = self.doc.blocks.get(*b) {
                                let data = im.data.clone();
                                match self.texture(&ctx, &data) {
                                    Some(t) => {
                                        painter.image(t, *r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                                    }
                                    None => {
                                        painter.rect_filled(*r, 2.0, layout::CODE_BG);
                                    }
                                }
                            }
                        }
                        Deco::Fill(..) => {}
                    }
                }
                for fr in flow.frags.iter().filter(|f| f.page == pi) {
                    painter.with_clip_rect(fr.clip.intersect(clip)).galley(fr.origin, fr.galley.clone(), layout::INK);
                }
                for (_, r) in marked.iter().filter(|r| r.0 == pi) {
                    let mut x = r.left();
                    let mut up = true;
                    let mut wave = vec![pos2(x, r.bottom() - 1.0)];
                    while x < r.right() {
                        x = (x + 2.5).min(r.right());
                        wave.push(pos2(x, r.bottom() + if up { 1.0 } else { -1.0 }));
                        up = !up;
                    }
                    painter.add(egui::Shape::line(wave, Stroke::new(1.0, Color32::from_rgb(214, 60, 50))));
                }
            }
            if let Some(b) = self.atom
                && let Some((_, r, _)) = flow.atoms.iter().find(|a| a.0 == b)
            {
                painter.rect_stroke(r.expand(2.0), 2.0, Stroke::new(2.0, EMBER), egui::StrokeKind::Outside);
                if matches!(self.doc.blocks.get(b), Some(Block::Image(_))) {
                    let h = Rect::from_center_size(r.max, egui::Vec2::splat(10.0));
                    painter.rect_filled(h, 2.0, EMBER);
                    painter.rect_stroke(h, 2.0, Stroke::new(1.0, Color32::WHITE), egui::StrokeKind::Inside);
                    if let Some(p) = pointer
                        && h.expand(4.0).contains(p)
                    {
                        ctx.set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                    }
                }
            }
            if !focused
                && self.doc.blocks.len() == 1
                && self.doc.para(Pid::top(0)).is_some_and(|p| p.is_empty())
                && let Some(fr) = flow.frags.first()
            {
                painter.text(
                    fr.origin,
                    egui::Align2::LEFT_TOP,
                    "Click here and start typing",
                    egui::FontId::proportional(11.0 * s),
                    Color32::from_rgb(170, 160, 150),
                );
            }
            if let Some(p) = ctx.input(|i| i.pointer.hover_pos())
                && resp.hovered()
                && let Some(Hit::Text(pos)) = flow.hit(p)
                && let Some(q) = self.doc.para(pos.p)
                && let Some(url) = q.style_at((pos.off + 1).min(q.len())).link
                && flow.caret(pos).is_some_and(|r| (r.center().y - p.y).abs() < r.height())
            {
                egui::Tooltip::always_open(ctx.clone(), ui.layer_id(), id.with("link"), egui::PopupAnchor::Pointer).gap(12.0).show(|ui| {
                    ui.label(format!("{url}\nCtrl+click to open"));
                });
            }
            if focused
                && self.atom.is_none()
                && let Some(r) = flow.caret(self.caret)
            {
                if !self.preedit.is_empty() {
                    let g = painter.layout_no_wrap(self.preedit.clone(), egui::FontId::proportional(r.height() * 0.7), layout::INK);
                    let pr = Rect::from_min_size(r.min, g.size());
                    painter.rect_filled(pr, 0.0, layout::PAPER);
                    painter.galley(r.min, g, layout::INK);
                    painter.line_segment([pr.left_bottom(), pr.right_bottom()], Stroke::new(1.0, layout::INK));
                }
                if resp.dragged() || self.has_sel() || ((now - self.blink) % 1.0) < 0.55 {
                    painter.line_segment([r.center_top(), r.center_bottom()], Stroke::new(1.6 * self.zoom.max(1.0), layout::INK));
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
            if (self.rev, self.caret, self.anchor) != before {
                self.blink = now;
            }
            self.flow = Some(flow);
        });
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/tabs/office/rich/editor/range_tests.rs"]
mod range_tests;
