//! Story's conversation on the shared node canvas (`ui::nodekit`): what a node looks like closed, and what the canvas
//! does to the graph. A node is edited in the Properties panel (properties.rs).

use super::model::*;
use super::{DialogueTab, Images, portrait_tex, runner};
use crate::theme::text::{BODY, SMALL};
use crate::ui::nodekit::{self, Card, Choice, HEAD, Habits, Layout, Link, NodeGroup, Nodes, ROW, Socket};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, Ui, Vec2, pos2, vec2};
use std::collections::{BTreeSet, HashMap};

/// Beside the text of a node, and around its rows.
const PAD: f32 = 10.0;
const ROW_PAD: f32 = 6.0;
/// One line of a node's text, and the room under the last one.
const LINE: f32 = 16.0;
const FOOT: f32 = 8.0;
/// About the width of a letter at `text::BODY`, on the wide side: a height is needed where nothing can be measured
/// (Tidy, a docked node), and a card with room to spare is better than one that cuts its text.
const LETTER: f32 = 7.0;
/// The longest text shown on the canvas; the Properties panel has all of it.
const LINE_ROWS: usize = 4;
const NOTE_ROWS: usize = 14;
/// Below this a double click on a text shows it at full size first, so that it can be typed in.
const TYPING_ZOOM: f32 = 0.75;
/// The gap to a node added to the right of another, and between nodes added to one node's several ways out.
pub(super) const BESIDE: f32 = 46.0;
pub(super) const BRANCH_STEP: f32 = 60.0;
/// How far a detached node moves aside, clear of the widest node.
const DETACH: f32 = 300.0;
/// The speaker's picture in the header.
const FACE: f32 = 18.0;
/// The tile behind the icon of a node's kind, and how strong its colour is.
const KIND_TILE: f32 = 20.0;
const KIND_FILL: u8 = 46;

pub fn node_w(ty: Ty) -> f32 {
    match ty {
        Ty::Choice => 270.0,
        Ty::Comment => 220.0,
        _ => 244.0,
    }
}

/// How many lines `text` takes in `width`, at least one and at most `most`.
fn text_rows(text: &str, width: f32, most: usize) -> usize {
    let letters = (width / LETTER) as usize;
    text.lines().map(|l| l.chars().count().div_ceil(letters).max(1)).sum::<usize>().max(1).min(most)
}

fn lines_of(n: &Node) -> usize {
    match n.ty {
        Ty::Line => text_rows(&runner::plain(&n.text), node_w(n.ty) - 2.0 * PAD, LINE_ROWS),
        Ty::Comment => text_rows(&n.text, node_w(n.ty) - 2.0 * PAD, NOTE_ROWS),
        _ => 0,
    }
}

fn row_count(n: &Node) -> usize {
    match n.ty {
        Ty::Choice | Ty::Random | Ty::Condition => n.port_count(),
        Ty::Set | Ty::Call => 1,
        _ => 0,
    }
}

pub fn node_h(n: &Node) -> f32 {
    let body = lines_of(n) as f32 * LINE + row_count(n) as f32 * ROW;
    if body > 0.0 { HEAD + body + FOOT } else { HEAD }
}

pub fn node_rect(n: &Node) -> Rect {
    Rect::from_min_size(pos2(n.x, n.y), vec2(node_w(n.ty), node_h(n)))
}

/// Where output `i` sits, from the node's corner: on its row when there are several ways out, else in the header.
fn out_at(n: &Node, i: usize) -> Vec2 {
    let branches = matches!(n.ty, Ty::Choice | Ty::Random | Ty::Condition);
    vec2(node_w(n.ty), if branches { HEAD + (i as f32 + 0.5) * ROW } else { HEAD * 0.5 })
}

/// The rows of a node: what it says, and what goes with it at the right.
fn rows_of(n: &Node) -> Vec<(String, String)> {
    let or = |s: &str, other: &str| if s.trim().is_empty() { other.to_string() } else { s.to_string() };
    match n.ty {
        Ty::Choice => n.options.iter().map(|o| (or(&o.text, "(empty)"), o.cond.clone())).collect(),
        Ty::Condition => vec![(or(&n.expr, "(no condition)"), "yes".into()), ("otherwise".into(), "no".into())],
        Ty::Set => vec![(or(&n.variable, "?"), format!("{} {}", n.op, n.value))],
        Ty::Call => vec![(or(&n.func, "?"), n.args.join(", "))],
        Ty::Random => {
            let all: f64 = n.outs.iter().map(|o| o.weight).sum();
            let share = |w: f64| if all > 0.0 { format!("{:.0}%", w / all * 100.0) } else { String::new() };
            n.outs.iter().enumerate().map(|(i, o)| (format!("Branch {}", i + 1), share(o.weight))).collect()
        }
        _ => vec![],
    }
}

fn title_of(d: &Dialogue, n: &Node) -> String {
    match n.ty {
        Ty::Line => d.character(&n.speaker).map_or("Narrator".to_string(), |c| c.name.clone()),
        _ => n.ty.label().to_string(),
    }
}

/// The quiet words after the title: the mood of a line, who a choice answers, where a jump goes.
fn detail_of(d: &Dialogue, g: &Graph, n: &Node) -> String {
    match n.ty {
        Ty::Line if n.expression.is_empty() => "neutral".into(),
        Ty::Line => n.expression.clone(),
        Ty::Choice => match asked_by(d, g, &n.id) {
            Some((who, _)) => format!("after {}", who.map_or("the narrator", |c| c.name.as_str())),
            None => crate::pl(format!("{} option(s)", n.options.len())),
        },
        Ty::Jump => d.graphs.iter().find(|g| g.id == n.graph).map_or("(pick a conversation)".to_string(), |g| g.name.clone()),
        Ty::Wait => format!("{} s", num_text(n.seconds)),
        Ty::Start => "begins here".into(),
        _ => String::new(),
    }
}

/// One group colour per node kind (docs/design.md, Colours); Jump and Wait only pass the flow on, so they stay quiet.
pub fn ty_colour(ty: Ty) -> Color32 {
    use crate::theme::*;
    match ty {
        Ty::Start => GROUP_4,
        Ty::Line => GROUP_2,
        Ty::Choice => GROUP_6,
        Ty::Condition => GROUP_7,
        Ty::Set => GROUP_3,
        Ty::Call => GROUP_5,
        Ty::Jump | Ty::Wait => TEXT_MUTED,
        Ty::Random => GROUP_8,
        Ty::End => GROUP_1,
        Ty::Comment => DECORATION,
    }
}

pub(super) fn icon(ty: Ty) -> &'static str {
    match ty {
        Ty::Start => "flag",
        Ty::Line => "dialogue",
        Ty::Choice => "fork",
        Ty::Condition => "condition",
        Ty::Set => "variable",
        Ty::Call => "function",
        Ty::Jump => "jump",
        Ty::Random => "dice",
        Ty::Wait => "pause",
        // Not "stop": that icon is red, for what stops or destroys.
        Ty::End => "finish",
        Ty::Comment => "note",
    }
}

/// A line of a conversation with its bold, colours and other marks, as the cards and the play test show it.
pub(super) fn line_job(text: &str, width: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = width;
    for s in runner::spans(text) {
        let color = s.color.as_deref().and_then(hex_color).unwrap_or(crate::theme::TEXT);
        let family = if s.bold { crate::theme::semibold() } else { egui::FontFamily::Proportional };
        let stroke = |on: bool| if on { Stroke::new(1.0, color) } else { Stroke::NONE };
        let format = egui::TextFormat {
            font_id: FontId::new(BODY, family),
            color,
            italics: s.italic,
            underline: stroke(s.underline),
            strikethrough: stroke(s.strike),
            ..Default::default()
        };
        job.append(&s.text, 0.0, format);
    }
    job
}

pub fn hex_color(s: &str) -> Option<Color32> {
    if let Some([r, g, b]) = crate::util::color::parse_rgb(s) {
        return Some(Color32::from_rgb(r, g, b));
    }
    Some(match s.trim().to_lowercase().as_str() {
        "red" => crate::theme::GROUP_1,
        "green" => crate::theme::GROUP_4,
        "blue" => crate::theme::GROUP_6,
        "yellow" => crate::theme::GROUP_3,
        "white" => crate::theme::TEXT,
        "black" => crate::theme::BACKGROUND,
        "orange" => crate::theme::GROUP_2,
        "purple" => crate::theme::GROUP_7,
        "pink" => crate::theme::GROUP_8,
        "cyan" => crate::theme::GROUP_5,
        "gray" | "grey" => crate::theme::TEXT_MUTED,
        _ => return None,
    })
}
/// A text of a node being typed on the canvas itself: a note, or one option of a choice.
#[derive(Clone, PartialEq, Debug)]
pub struct Inline {
    pub node: String,
    pub option: Option<usize>,
    /// It has not had the keyboard yet.
    pub fresh: bool,
}

/// The numbers the canvas knows nodes by; the story's own ids are text. A node keeps its number while Kiln is open, so
/// what is picked or dragged stays the same node from frame to frame.
#[derive(Default)]
pub struct Numbers {
    by_name: HashMap<String, u32>,
    names: Vec<String>,
}

impl Numbers {
    fn of(&mut self, name: &str) -> u32 {
        if let Some(n) = self.by_name.get(name) {
            return *n;
        }
        self.names.push(name.to_string());
        let number = self.names.len() as u32;
        self.by_name.insert(name.to_string(), number);
        number
    }
    fn find(&self, name: &str) -> Option<u32> {
        self.by_name.get(name).copied()
    }
    fn name(&self, number: u32) -> Option<&str> {
        self.names.get((number as usize).checked_sub(1)?).map(String::as_str)
    }
}

#[derive(Default)]
pub struct Cv {
    pub view: nodekit::View,
    /// Open the conversation anew at the next frame: another one, or the same one laid out again.
    pub open_next: bool,
    numbers: Numbers,
    /// Nodes were moved and stand between whole numbers until the pointer lets go.
    loose: bool,
}

/// What the canvas asks of the tab, done after the canvas is drawn.
enum Ask {
    AddAfter(String),
    Duplicate,
    Unplug(Vec<String>),
    Detach(String),
    PlayFrom(String),
    /// Edit it in the panel.
    Edit(String),
    Type(Inline),
}

/// One conversation as the canvas sees it.
struct Script<'a> {
    d: &'a mut Dialogue,
    images: &'a mut Images,
    numbers: &'a mut Numbers,
    inline: &'a mut Option<Inline>,
    gi: usize,
    /// Where each node is in the conversation's list.
    index: HashMap<u32, usize>,
    /// Groups and bends as the canvas keeps them; `save_layout` writes them back into the story's own form.
    layout: Layout,
    /// The node drawn over the others: the selected one.
    top: Option<u32>,
    playing: Option<u32>,
    asked: Option<Ask>,
    moved: bool,
}

impl<'a> Script<'a> {
    fn new(
        d: &'a mut Dialogue,
        images: &'a mut Images,
        numbers: &'a mut Numbers,
        inline: &'a mut Option<Inline>,
        gi: usize,
        top: &str,
        playing: Option<&str>,
    ) -> Self {
        let mut s = Script {
            d,
            images,
            numbers,
            inline,
            gi,
            index: HashMap::new(),
            layout: Layout::default(),
            top: None,
            playing: None,
            asked: None,
            moved: false,
        };
        s.count();
        s.top = s.numbers.find(top);
        s.playing = playing.and_then(|id| s.numbers.find(id));
        for l in s.links() {
            let bends = s.node(l.from).and_then(|n| n.bends.get(&n.port_id(l.out))).cloned();
            if let Some(bends) = bends.filter(|b| !b.is_empty()) {
                s.layout.bends.insert(l.key(), bends);
            }
        }
        for g in &s.d.graphs[gi].groups {
            let members = g.members.iter().map(|m| s.numbers.of(m)).collect();
            s.layout.groups.push(NodeGroup { name: g.name.clone(), members, collapsed: false, colour: g.colour, home: None });
        }
        s
    }

    fn graph(&self) -> &Graph {
        &self.d.graphs[self.gi]
    }

    /// Numbers the nodes again after some came or went.
    fn count(&mut self) {
        self.index = self.d.graphs[self.gi].nodes.iter().enumerate().map(|(i, n)| (self.numbers.of(&n.id), i)).collect();
    }

    fn node(&self, id: u32) -> Option<&Node> {
        self.graph().nodes.get(*self.index.get(&id)?)
    }

    fn node_mut(&mut self, id: u32) -> Option<&mut Node> {
        self.d.graphs[self.gi].nodes.get_mut(*self.index.get(&id)?)
    }

    fn save_layout(&mut self) {
        let links = self.links();
        let groups = self.layout.groups.iter().map(|g| Group {
            name: g.name.clone(),
            colour: g.colour,
            members: g.members.iter().filter_map(|m| self.numbers.name(*m)).map(str::to_string).collect(),
        });
        self.d.graphs[self.gi].groups = groups.collect();
        for n in &mut self.d.graphs[self.gi].nodes {
            n.bends.clear();
        }
        for l in links {
            let Some(bends) = self.layout.bends.get(&l.key()).cloned() else { continue };
            if let Some(n) = self.node_mut(l.from) {
                n.bends.insert(n.port_id(l.out), bends);
            }
        }
    }

    /// The text field over a note or an option. True when the text changed.
    fn type_on_card(&mut self, ui: &mut Ui, at: usize, card: Rect) -> bool {
        let Some(typing) = self.inline.as_mut() else { return false };
        let Some(n) = self.d.graphs[self.gi].nodes.get_mut(at).filter(|n| n.id == typing.node) else { return false };
        let below = card.top() + HEAD;
        let (area, field) = match typing.option {
            None => {
                let area = Rect::from_min_max(pos2(card.left() + ROW_PAD, below), card.max - vec2(ROW_PAD, ROW_PAD));
                (area, crate::theme::kit::TextEdit::multiline(&mut n.text).desired_rows(1))
            }
            Some(k) => {
                let Some(o) = n.options.get_mut(k) else {
                    *self.inline = None;
                    return false;
                };
                (row_rect(card, k), crate::theme::kit::TextEdit::singleline(&mut o.text))
            }
        };
        let r = ui.put(
            area,
            field
                .id(egui::Id::unique("story_inline"))
                .font(FontId::proportional(BODY))
                .desired_width(area.width())
                .background_color(crate::theme::FIELD),
        );
        if typing.fresh {
            r.request_focus();
            typing.fresh = false;
        } else if !r.has_focus() {
            *self.inline = None;
        }
        r.changed()
    }
}

fn row_rect(card: Rect, row: usize) -> Rect {
    let top = card.top() + HEAD + row as f32 * ROW;
    Rect::from_min_max(pos2(card.left() + ROW_PAD, top + 1.0), pos2(card.right() - ROW_PAD, top + ROW - 1.0))
}

impl Nodes for Script<'_> {
    fn ids(&self) -> Vec<u32> {
        let mut ids: Vec<u32> = self.graph().nodes.iter().filter_map(|n| self.numbers.find(&n.id)).collect();
        // The last one drawn is on top.
        ids.sort_by_key(|id| Some(*id) == self.top);
        ids
    }
    fn at(&self, id: u32) -> Pos2 {
        self.node(id).map_or(Pos2::ZERO, |n| pos2(n.x, n.y))
    }
    fn move_by(&mut self, id: u32, by: Vec2) {
        self.shift(&[id], by);
    }
    /// Docked nodes go along; one dragged away on its own comes loose. Bends between two moved nodes keep their shape.
    fn shift(&mut self, ids: &[u32], by: Vec2) {
        if by == Vec2::ZERO {
            return;
        }
        let mut together: Vec<String> = ids.iter().filter_map(|id| self.numbers.name(*id)).map(str::to_string).collect();
        for id in together.clone() {
            let graph = &mut self.d.graphs[self.gi];
            if let Some(n) = graph.node_mut(&id)
                && !together.contains(&n.parent)
            {
                n.parent.clear();
            }
            for child in children(graph, &id) {
                if !together.contains(&child) {
                    together.push(child);
                }
            }
        }
        for n in self.d.graphs[self.gi].nodes.iter_mut().filter(|n| together.contains(&n.id)) {
            n.x += by.x;
            n.y += by.y;
        }
        let moved: Vec<u32> = together.iter().filter_map(|id| self.numbers.find(id)).collect();
        for l in self.links() {
            if moved.contains(&l.from)
                && moved.contains(&l.to)
                && let Some(bends) = self.layout.bends.get_mut(&l.key())
            {
                for b in bends {
                    *b = [b[0] + by.x, b[1] + by.y];
                }
            }
        }
        self.moved = true;
    }
    fn width(&self, id: u32) -> f32 {
        self.node(id).map_or(nodekit::WIDTH, |n| node_w(n.ty))
    }
    fn ground(&self, id: u32) -> Color32 {
        use crate::theme::{BAR, DECORATION};
        // A note reads as paper, not as a step of the conversation.
        if self.node(id).is_some_and(|n| n.ty == Ty::Comment) { BAR.lerp_to_gamma(DECORATION, 0.18) } else { BAR }
    }
    fn card(&self, id: u32) -> Option<Card> {
        let n = self.node(id)?;
        Some(Card { title: title_of(self.d, n), tip: n.ty.desc(), tint: ty_colour(n.ty), height: node_h(n), removable: n.ty != Ty::Start })
    }
    fn head(&mut self, ui: &mut Ui, id: u32, head: Rect, card: &Card) {
        let Some(n) = self.node(id) else { return };
        let detail = detail_of(self.d, self.graph(), n);
        let ty = n.ty;
        let who = if ty == Ty::Line { self.d.character(&n.speaker) } else { None };
        let picture = portrait_tex(who, &n.expression);
        let who = who.map(|c| {
            let ground = hex_color(&c.color).unwrap_or(crate::theme::TEXT_MUTED);
            ([ground.r(), ground.g(), ground.b()], c.name.clone())
        });
        let face = picture.and_then(|t| self.images.tex(ui.ctx(), t));
        let mark = head.left_center() + vec2(PAD + FACE * 0.5, 0.0);
        let p = ui.painter();
        match (face, who) {
            (Some(face), _) => {
                let size = Vec2::splat(FACE);
                egui::Image::new((face, size)).corner_radius(FACE * 0.5).paint_at(ui, Rect::from_center_size(mark, size));
            }
            (None, Some((ground, name))) => crate::ui::avatar::paint(p, mark, FACE, &name, ground),
            (None, None) => {
                p.rect_filled(Rect::from_center_size(mark, Vec2::splat(KIND_TILE)), 4.0, crate::theme::a(card.tint, KIND_FILL));
                crate::theme::glyph(p, icon(ty), mark, card.tint);
            }
        }
        let left = mark.x + FACE * 0.5 + 8.0;
        let font = FontId::new(BODY, crate::theme::semibold());
        let room = head.right() - PAD - left;
        let title = pos2(left, head.center().y);
        let title = crate::theme::text_fit(p, title, Align2::LEFT_CENTER, &card.title, font, crate::theme::TEXT, room, false);
        let from = title.right() + 8.0;
        let room = head.right() - PAD - from;
        // Less room than a few letters: a lone "…" says nothing.
        if !detail.is_empty() && room > 24.0 {
            let at = pos2(from, head.center().y);
            let font = FontId::proportional(SMALL);
            crate::theme::text_fit(p, at, Align2::LEFT_CENTER, &detail, font, crate::theme::TEXT_MUTED, room, false);
        }
    }
    fn body(&mut self, ui: &mut Ui, id: u32, card: Rect) -> bool {
        let Some(&at) = self.index.get(&id) else { return false };
        let Some(n) = self.node(id) else { return false };
        draw_body(ui.painter(), n, card);
        if self.inline.as_ref().is_some_and(|i| i.node == n.id) { self.type_on_card(ui, at, card) } else { false }
    }
    fn inputs(&self, id: u32) -> Vec<Socket> {
        if self.node(id).is_none_or(|n| !n.ty.has_input()) {
            return vec![];
        }
        vec![Socket { port: 0, at: vec2(0.0, HEAD * 0.5), colour: crate::theme::TEXT_MUTED, source: None }]
    }
    fn outputs(&self, id: u32) -> Vec<Socket> {
        let Some(n) = self.node(id) else { return vec![] };
        let socket = |port| Socket { port, at: out_at(n, port), colour: crate::theme::TEXT_MUTED, source: None };
        (0..n.port_count()).map(socket).collect()
    }
    fn links(&self) -> Vec<Link> {
        let of = |n: &Node| -> Vec<Link> {
            let Some(from) = self.numbers.find(&n.id) else { return vec![] };
            let to = |(out, to): (usize, &str)| {
                let to = self.numbers.find(to)?;
                let hidden = self.node(to)?.parent == n.id;
                Some(Link { from, out, to, input: 0, hidden })
            };
            n.targets().filter_map(to).collect()
        };
        self.graph().nodes.iter().flat_map(of).collect()
    }
    fn connect(&mut self, from: u32, out: usize, to: u32, _input: usize) -> Result<(), String> {
        if from == to {
            return Err("A node cannot lead to itself".into());
        }
        let Some(to) = self.numbers.name(to).map(str::to_string) else { return Ok(()) };
        if let Some(n) = self.node_mut(from) {
            n.set_port(&n.port_id(out), &to);
        }
        Ok(())
    }
    fn disconnect(&mut self, to: u32, _input: usize) {
        for l in self.links().into_iter().filter(|l| l.to == to) {
            self.cut(l);
        }
    }
    fn cut(&mut self, link: Link) {
        if let Some(n) = self.node_mut(link.from) {
            n.set_port(&n.port_id(link.out), "");
        }
    }
    fn remove(&mut self, id: u32) {
        let Some(name) = self.numbers.name(id).map(str::to_string) else { return };
        self.d.graphs[self.gi].remove_node(&name);
        self.layout.forget(id);
        self.count();
    }
    fn choices(&self) -> Vec<Choice> {
        ADD_ORDER.iter().map(|t| Choice { group: "", title: t.label(), tip: t.desc(), colour: ty_colour(*t) }).collect()
    }
    fn add(&mut self, choice: usize, at: Pos2) -> Option<u32> {
        self.add_from(choice, at, None)
    }
    fn add_from(&mut self, choice: usize, at: Pos2, from: Option<(u32, usize)>) -> Option<u32> {
        let ty = *ADD_ORDER.get(choice)?;
        let from = from.and_then(|(node, port)| Some((self.numbers.name(node)?.to_string(), port)));
        let id = add_node(&mut self.d.graphs[self.gi], ty, at, from);
        self.count();
        self.numbers.find(&id)
    }
    fn layout(&self) -> &Layout {
        &self.layout
    }
    fn layout_mut(&mut self) -> &mut Layout {
        &mut self.layout
    }
    fn habits(&self) -> Habits {
        Habits { flow: true, number_keys: true, wheel_zooms: true, names_below: 0.6, zoom: 0.2..=2.0, map: true }
    }
    fn menu(&mut self, ui: &mut Ui, picked: &[u32]) -> bool {
        use crate::ui::menu::{item, item_if};
        let ids: Vec<String> = picked.iter().filter_map(|id| self.numbers.name(*id)).map(str::to_string).collect();
        let mut ask = None;
        if let ([id], Some(n)) = (ids.as_slice(), picked.first().and_then(|id| self.node(*id))) {
            let after = item_if(ui, free_port(n).is_some(), "plus", "Add after…  Ctrl+Enter");
            if after.on_disabled_hover_text("It has no free way out").clicked() {
                ask = Some(Ask::AddAfter(id.clone()));
            }
            if n.ty != Ty::Comment && item(ui, "play", "Play from here").clicked() {
                ask = Some(Ask::PlayFrom(id.clone()));
            }
            if !n.parent.is_empty()
                && item(ui, "unlink", "Detach from the node above").on_hover_text("It stays connected, and moves on its own").clicked()
            {
                ask = Some(Ask::Detach(id.clone()));
            }
        }
        let can_copy = picked.iter().any(|id| self.node(*id).is_some_and(|n| n.ty != Ty::Start));
        if item_if(ui, can_copy, "duplicate", "Duplicate  Ctrl+D").on_disabled_hover_text("A conversation has one start").clicked() {
            ask = Some(Ask::Duplicate);
        }
        let wired = self.links().iter().any(|l| picked.contains(&l.from) || picked.contains(&l.to));
        if item_if(ui, wired, "unlink", "Unplug").on_disabled_hover_text("Nothing is connected to it").clicked() {
            ask = Some(Ask::Unplug(ids.clone()));
        }
        if ask.is_some() {
            self.asked = ask;
            ui.close();
        }
        false
    }
    fn kept(&self) -> &'static str {
        "Every conversation keeps its start"
    }
    fn opened(&mut self, id: u32, at: Vec2) {
        let Some(n) = self.node(id) else { return };
        let row = ((at.y - HEAD) / ROW).floor();
        let option = (row >= 0.0 && (row as usize) < n.options.len()).then_some(row as usize);
        self.asked = Some(match n.ty {
            Ty::Comment => Ask::Type(Inline { node: n.id.clone(), option: None, fresh: true }),
            Ty::Choice if option.is_some() => Ask::Type(Inline { node: n.id.clone(), option, fresh: true }),
            _ => Ask::Edit(n.id.clone()),
        });
    }
    fn playing(&self) -> Option<u32> {
        self.playing
    }
}

fn draw_body(p: &egui::Painter, n: &Node, card: Rect) {
    if !n.parent.is_empty() {
        // Docked under another node: a short bar instead of a wire.
        let x = card.left() + 22.0;
        p.line_segment([pos2(x, card.top() - DOCK_GAP), pos2(x, card.top())], Stroke::new(4.0, ty_colour(n.ty)));
    }
    let lines = lines_of(n);
    if lines > 0 {
        let text = if n.text.is_empty() { "…" } else { n.text.as_str() };
        let width = card.width() - 2.0 * PAD;
        let mut job = if n.ty == Ty::Line {
            line_job(text, width)
        } else {
            egui::text::LayoutJob::simple(text.to_string(), FontId::proportional(BODY), crate::theme::TEXT, width)
        };
        job.wrap.max_rows = lines;
        let galley = p.layout_job(job);
        p.with_clip_rect(card.intersect(p.clip_rect())).galley(card.min + vec2(PAD, HEAD), galley, crate::theme::TEXT);
    }
    for (i, (left, right)) in rows_of(n).into_iter().enumerate() {
        let r = row_rect(card, i);
        p.rect_filled(r, 4.0, crate::theme::CONTROL);
        let small = FontId::proportional(SMALL);
        let end = r.right_center() - vec2(ROW_PAD, 0.0);
        let mut room = r.width() - 2.0 * ROW_PAD;
        if !right.is_empty() {
            let right = crate::theme::text_fit(p, end, Align2::RIGHT_CENTER, &right, small, crate::theme::TEXT_MUTED, room * 0.5, false);
            room -= right.width() + 8.0;
        }
        let start = r.left_center() + vec2(ROW_PAD, 0.0);
        crate::theme::text_fit(p, start, Align2::LEFT_CENTER, &left, FontId::proportional(BODY), crate::theme::TEXT, room, false);
    }
}

/// The first way out of a node that leads nowhere yet.
pub(super) fn free_port(n: &Node) -> Option<usize> {
    (0..n.port_count()).find(|k| n.port_target(&n.port_id(*k)).is_empty())
}

/// Adds a node, connected to the way out `from`. A line goes on with the speaker of the line before it.
fn add_node(g: &mut Graph, ty: Ty, at: Pos2, from: Option<(String, usize)>) -> String {
    let mut n = Node::new(ty, at.x.round(), at.y.round());
    let id = n.id.clone();
    // A note is no part of the conversation, so nothing leads to it.
    let from = from.filter(|_| ty.has_input());
    if ty == Ty::Line
        && let Some((before, _)) = &from
        && let Some(line) = line_before(g, before)
    {
        n.speaker = line.speaker.clone();
        n.expression = line.expression.clone();
        n.side = line.side.clone();
    }
    g.nodes.push(n);
    if let Some((node, port)) = from
        && let Some(f) = g.node_mut(&node)
    {
        f.set_port(&f.port_id(port), &id);
    }
    id
}

/// `id` itself if it is a line, else the nearest line that leads to it.
fn line_before<'a>(g: &'a Graph, id: &str) -> Option<&'a Node> {
    let mut at = g.node(id)?;
    // Far enough for any real choice between two lines, and an end for a loop.
    for _ in 0..7 {
        if at.ty == Ty::Line {
            return Some(at);
        }
        at = g.nodes.iter().find(|x| x.targets().any(|(_, t)| t == at.id))?;
    }
    None
}

/// Takes out every wire to and from `ids`.
fn unplug(g: &mut Graph, ids: &[String]) {
    for n in &mut g.nodes {
        let all = ids.contains(&n.id);
        for port in (0..n.port_count()).map(|i| n.port_id(i)).collect::<Vec<_>>() {
            if all || ids.iter().any(|id| id == n.port_target(&port)) {
                n.set_port(&port, "");
                n.bends.remove(&port);
            }
        }
    }
}

impl DialogueTab {
    pub(super) fn picked_ids(&self) -> Vec<String> {
        let mut v: Vec<String> = self.more.iter().cloned().collect();
        if !self.sel.is_empty() && !self.more.contains(&self.sel) {
            v.push(self.sel.clone());
        }
        v
    }
    pub(super) fn delete_picked(&mut self) {
        for id in self.picked_ids() {
            self.remove_node(&id);
        }
        self.more.clear();
    }
    pub(super) fn duplicate_picked(&mut self) {
        let Some(gi) = self.d.graphs.iter().position(|g| g.id == self.gid) else { return };
        let ids = self.picked_ids();
        let mut renamed: HashMap<String, String> = HashMap::new();
        let mut copies = vec![];
        for n in self.d.graphs[gi].nodes.iter().filter(|n| ids.contains(&n.id) && n.ty != Ty::Start) {
            let mut c = n.clone();
            c.id = uid("n");
            c.x += 40.0;
            c.y += 40.0;
            for list in c.bends.values_mut() {
                for q in list {
                    q[0] += 40.0;
                    q[1] += 40.0;
                }
            }
            renamed.insert(n.id.clone(), c.id.clone());
            copies.push(c);
        }
        for c in &mut copies {
            // A copy hangs under the copy of its parent; without one it stands by itself.
            c.parent = renamed.get(&c.parent).cloned().unwrap_or_default();
            for i in 0..c.port_count() {
                let port = c.port_id(i);
                if let Some(new) = renamed.get(c.port_target(&port)) {
                    let new = new.clone();
                    c.set_port(&port, &new);
                }
            }
        }
        if copies.is_empty() {
            return;
        }
        self.more = copies.iter().skip(1).map(|c| c.id.clone()).collect();
        self.sel = copies[0].id.clone();
        self.d.graphs[gi].nodes.extend(copies);
        self.mark_struct();
    }
    pub(super) fn group_picked(&mut self) {
        self.cv.view.group_picked();
    }

    pub(super) fn detach(&mut self, id: &str) {
        let Some(gi) = self.gi() else { return };
        if let Some(n) = self.d.graphs[gi].node_mut(id) {
            n.parent.clear();
            n.x += DETACH;
            self.mark_struct();
        }
    }

    /// Adds a node docked under `parent`.
    pub(super) fn add_child(&mut self, parent: &str, ty: Ty) {
        let Some(gi) = self.gi() else { return };
        let g = &mut self.d.graphs[gi];
        let Some((at, free)) = g.node(parent).and_then(|p| Some((pos2(p.x, p.y + node_h(p) + DOCK_GAP), free_port(p)?))) else { return };
        let id = add_node(g, ty, at, Some((parent.to_string(), free)));
        if let Some(n) = g.node_mut(&id) {
            n.parent = parent.to_string();
        }
        self.sel = id;
        self.more.clear();
        self.mark_struct();
    }

    /// Opens the Add card for a node after the selected one, connected to its first free way out: under it, where the
    /// node goes. With a `kind` (its place in `ADD_ORDER`) that node is added at once, to the right, or in the middle of
    /// the view when nothing with a free way out is selected.
    pub(super) fn add_after_selected(&mut self, kind: Option<usize>) {
        let after = self.gi().and_then(|gi| self.d.graphs[gi].node(&self.sel));
        let Some(n) = after.filter(|n| kind.is_none() || free_port(n).is_some()) else {
            if let Some(kind) = kind {
                self.cv.view.add_kind(kind, None, None);
            }
            return;
        };
        let free = free_port(n);
        let r = node_rect(n);
        let at = match (kind, free) {
            (Some(_), Some(port)) => pos2(r.right() + BESIDE, r.top() + port as f32 * BRANCH_STEP),
            _ => pos2(r.left(), r.bottom() + DOCK_GAP),
        };
        let from = free.map(|port| (self.cv.numbers.of(&n.id), port));
        self.inline = None;
        match kind {
            Some(kind) => self.cv.view.add_kind(kind, Some(at), from),
            None => self.cv.view.open_add_at(at, from),
        }
    }

    /// Puts the node being played in the middle of the canvas.
    pub(super) fn follow_node(&mut self, id: &str) {
        if let Some(n) = self.gi().and_then(|gi| self.d.graphs[gi].node(id)) {
            self.cv.view.centre(node_rect(n).center());
        }
    }

    pub(super) fn canvas(&mut self, ui: &mut Ui) {
        let Some(gi) = self.gi() else {
            let rect = ui.available_rect_before_wrap();
            ui.allocate_rect(rect, egui::Sense::hover());
            crate::wallpaper::solid(ui, rect, crate::wallpaper::Solid::Canvas);
            let buttons = ["New conversation", "Add the sample story"];
            match crate::theme::empty_state(ui, rect, "No conversation yet", "", &buttons) {
                Some(0) => self.ask_new_graph(),
                Some(_) => self.sample_asked = true,
                None => {}
            }
            return;
        };
        if std::mem::take(&mut self.cv.open_next) {
            // At full size from its start: a whole conversation is too small to read. Fit shows all of it.
            let start = self.d.graphs[gi].nodes.iter().find(|n| n.ty == Ty::Start);
            self.cv.view.open_at(start.map(node_rect));
        }
        let ctx = ui.ctx().clone();
        if self.prompt.is_none() && !self.sel.is_empty() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter)) {
            self.add_after_selected(None);
        }
        dock(&mut self.d.graphs[gi], &node_h);

        let playing = self.runner.as_ref().filter(|r| self.panels.play_test && r.graph == self.gid).map(|r| r.node.clone());
        let cv = &mut self.cv;
        let salt = ("story", cv.numbers.of(&self.gid));
        let mut script = Script::new(&mut self.d, &mut self.images, &mut cv.numbers, &mut self.inline, gi, &self.sel, playing.as_deref());
        let known = |script: &Script, id: &str| script.numbers.find(id).filter(|n| script.index.contains_key(n));
        let before: BTreeSet<u32> = self.more.iter().chain([&self.sel]).filter_map(|id| known(&script, id)).collect();
        cv.view.picks.set = before.clone();
        crate::wallpaper::solid(ui, ui.available_rect_before_wrap(), crate::wallpaper::Solid::Canvas);
        let changed = nodekit::show(ui, salt, &mut script, &mut cv.view);
        if changed {
            script.save_layout();
        }
        cv.loose |= script.moved;
        let asked = script.asked.take();
        if cv.view.picks.set != before {
            let picked: Vec<String> = cv.view.picks.set.iter().filter_map(|n| script.numbers.name(*n)).map(str::to_string).collect();
            // The selected node stays the selected one while others are picked beside it.
            if !picked.contains(&self.sel) {
                self.sel = picked.first().cloned().unwrap_or_default();
            }
            self.more = picked.into_iter().filter(|id| *id != self.sel).collect();
        }
        if changed {
            self.mark_struct();
        }
        if self.cv.loose && !ctx.input(|i| i.pointer.any_down()) {
            self.cv.loose = false;
            settle(&mut self.d.graphs[gi]);
        }
        if let Some(ask) = asked {
            self.answer(ask, &ctx);
        }
        if !ctx.text_edit_focused() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::D)) {
            self.duplicate_picked();
        }
    }

    fn answer(&mut self, ask: Ask, ctx: &egui::Context) {
        let Some(gi) = self.gi() else { return };
        match ask {
            Ask::AddAfter(id) => {
                self.sel = id;
                self.add_after_selected(None);
            }
            Ask::Duplicate => self.duplicate_picked(),
            Ask::Unplug(ids) => {
                unplug(&mut self.d.graphs[gi], &ids);
                self.mark_struct();
            }
            Ask::Detach(id) => self.detach(&id),
            Ask::PlayFrom(id) => {
                self.sel = id;
                self.panels.want = Some(super::docks::PLAY);
                self.start_test(true);
            }
            Ask::Edit(id) => {
                self.sel = id;
                self.panels.want = Some(super::docks::PROPERTIES);
                self.type_main = true;
            }
            Ask::Type(inline) => {
                if self.cv.view.scale() < TYPING_ZOOM
                    && let Some(n) = self.d.graphs[gi].node(&inline.node)
                {
                    self.cv.view.full_size(node_rect(n).center());
                }
                self.inline = Some(inline);
            }
        }
        ctx.request_repaint();
    }
}

/// Puts what was dragged on whole numbers, which keeps the saved story free of noise.
fn settle(g: &mut Graph) {
    for n in &mut g.nodes {
        (n.x, n.y) = (n.x.round(), n.y.round());
        for b in n.bends.values_mut().flatten() {
            *b = [b[0].round(), b[1].round()];
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/story/tabs/dialogue/canvas/by_hand.rs"]
mod by_hand;
