use crate::formats::csv::write_csv;
use crate::ui::date::{MONTHS, shift, short as short_date, today as today_s};
use crate::ui::{colour, window};
use crate::{
    modules::{Level, Tab, TabCtx, notify},
    theme,
};
use eframe::egui::{self, Color32, Rect, Stroke, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};

#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
struct Comment {
    date: String,
    text: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
struct Card {
    id: u32,
    title: String,
    text: String,
    kind: u8,
    icon: String,
    labels: Vec<usize>,
    start: String,
    due: String,
    who: String,
    priority: u8,
    points: u32,
    checks: Vec<(bool, String)>,
    images: Vec<u32>,
    parent: u32,
    blocks: Vec<u32>,
    comments: Vec<Comment>,
    log: Vec<(String, String)>,
    cover: Option<[u8; 3]>,
    archived: bool,
    created: String,
    files: Vec<String>,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Column {
    name: String,
    cards: Vec<Card>,
    color: [u8; 3],
    wip: u32,
    state: u8,
    folded: bool,
}
impl Default for Column {
    fn default() -> Self {
        Column { name: "New column".into(), cards: vec![], color: [130, 120, 112], wip: 0, state: 1, folded: false }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Bd {
    name: String,
    key: String,
    icon: String,
    color: [u8; 3],
    columns: Vec<Column>,
    labels: Vec<(String, [u8; 3])>,
    next_id: u32,
    link: String,
    kinds: Vec<String>,
    prios: Vec<String>,
}
impl Bd {
    fn kind_names(&self) -> Vec<String> {
        (0..KINDS.len()).map(|k| self.kind_name(k as u8)).collect()
    }
    fn prio_names(&self) -> Vec<String> {
        (0..PRIORITY.len()).map(|p| self.prio_name(p as u8)).collect()
    }
    fn kind_name(&self, k: u8) -> String {
        let k = (k as usize).min(KINDS.len() - 1);
        self.kinds.get(k).filter(|n| !n.trim().is_empty()).cloned().unwrap_or_else(|| KINDS[k].0.to_string())
    }
    fn prio_name(&self, p: u8) -> String {
        let p = (p as usize).min(PRIORITY.len() - 1);
        self.prios.get(p).filter(|n| !n.trim().is_empty()).cloned().unwrap_or_else(|| PRIORITY[p].to_string())
    }
}
impl Default for Bd {
    fn default() -> Self {
        Bd {
            name: "Board".into(),
            key: "KLN".into(),
            icon: "📋".into(),
            color: [232, 132, 72],
            columns: [
                ("Backlog", 0, [130, 120, 112]),
                ("To do", 1, [92, 160, 232]),
                ("Doing", 2, [232, 180, 80]),
                ("Review", 2, [168, 120, 220]),
                ("Done", 3, [130, 196, 100]),
            ]
            .iter()
            .map(|(n, s, c)| Column { name: n.to_string(), state: *s, color: *c, ..Column::default() })
            .collect(),
            labels: vec![
                ("Art".into(), [214, 96, 150]),
                ("Code".into(), [92, 160, 232]),
                ("Audio".into(), [150, 204, 110]),
                ("Writing".into(), [232, 180, 80]),
                ("Bug".into(), [232, 92, 80]),
            ],
            next_id: 0,
            link: String::new(),
            kinds: vec![],
            prios: vec![],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Doc {
    v: u32,
    boards: Vec<Bd>,
    next_img: u32,
}
impl Default for Doc {
    fn default() -> Self {
        Doc { v: 2, boards: vec![Bd::default()], next_img: 0 }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
struct Open {
    open: Vec<usize>,
    active: usize,
    split: Option<usize>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Legacy {
    columns: Vec<Column>,
    labels: Vec<(String, [u8; 3])>,
    next_img: u32,
}

/// The place of an epic in `KINDS`: the card others are part of.
const EPIC: u8 = 3;
const KINDS: [(&str, Color32); 6] = [
    ("Task", crate::theme::GROUP_6),
    ("Bug", crate::theme::GROUP_1),
    ("Story", crate::theme::GROUP_4),
    ("Epic", crate::theme::GROUP_7),
    ("Idea", crate::theme::GROUP_2),
    ("Chore", crate::theme::TEXT_MUTED),
];
const PRIORITY: [&str; 5] = ["None", "Low", "Medium", "High", "Urgent"];
pub const STATES: [&str; 5] = ["Backlog", "To do", "In progress", "Done", "Cancelled"];
const GROUPS: [&str; 6] = ["No swimlanes", "Owner", "Priority", "Type", "Epic", "Label"];
const PALETTE: [[u8; 3]; 12] = [
    [214, 96, 150],
    [92, 160, 232],
    [150, 204, 110],
    [232, 180, 80],
    [232, 92, 80],
    [168, 120, 220],
    [72, 170, 180],
    [220, 132, 72],
    [130, 120, 112],
    [236, 206, 90],
    [110, 132, 220],
    [200, 110, 200],
];
struct Live {
    mtime: Option<SystemTime>,
    bytes: Vec<u8>,
}
struct Img {
    png: Arc<Vec<u8>>,
    rgba: Arc<Vec<u8>>,
    w: u32,
    h: u32,
    tex: Option<egui::TextureHandle>,
}
#[derive(Clone, Copy, PartialEq)]
enum View {
    Board,
    List,
    Calendar,
    Roadmap,
    Archive,
}
#[path = "board/actions.rs"]
mod actions;
#[path = "board/bars.rs"]
mod bars;
#[path = "board/bulk.rs"]
mod bulk;
#[path = "board/calendar.rs"]
mod calendar;
#[path = "board/card.rs"]
mod card;
#[path = "board/columns.rs"]
mod columns;
#[path = "board/docks.rs"]
mod docks;
#[path = "board/fields.rs"]
mod fields;
#[path = "board/filter.rs"]
mod filter;
#[path = "board/list.rs"]
mod list;
#[path = "board/marks.rs"]
mod marks;
#[path = "board/panel.rs"]
mod panel;
#[path = "board/roadmap.rs"]
mod roadmap;
#[derive(Clone, PartialEq, Default)]
struct Quick {
    overdue: bool,
    soon: bool,
    high: bool,
    blocked: bool,
    hide_done: bool,
    who: String,
    kinds: u8,
}
#[derive(Clone, Copy)]
struct Show {
    key: bool,
    kind: bool,
    prio: bool,
    labels: bool,
    dates: bool,
    who: bool,
    points: bool,
    checks: bool,
    /// What an unfinished card holds up.
    blocks: bool,
    /// How many comments and linked files it has.
    talk: bool,
    pics: bool,
}
impl Default for Show {
    fn default() -> Self {
        Show {
            key: true,
            kind: false,
            prio: true,
            labels: true,
            dates: true,
            who: true,
            points: false,
            checks: true,
            blocks: true,
            talk: true,
            pics: true,
        }
    }
}
struct Zone {
    b: usize,
    col: usize,
    lane: Option<String>,
    day: Option<String>,
    rect: Rect,
    cards: Vec<(f32, u32)>,
}
#[derive(Clone, Copy)]
struct CheckDrag(usize);
enum Act {
    Pick(usize, u32, egui::Modifiers, Vec<u32>),
    PickIfNot(usize, u32),
    Drag(usize, u32),
    Open(usize, u32),
    Move {
        b: usize,
        ids: Vec<u32>,
        to: usize,
        col: usize,
        before: Option<u32>,
        lane: Option<String>,
    },
    New {
        b: usize,
        col: usize,
        title: String,
        parent: u32,
        lane: Option<String>,
    },
    Each(Edit),
    /// The picked cards to a column of their own board.
    Status(usize),
    Link(usize, u32, u32, bool),
    ColOp(usize, usize, ColOp),
    Cmd(&'static str),
    /// The card panel large in the middle, or back at the side.
    Large,
    Due(usize, Vec<u32>, String),
}
#[derive(Clone)]
enum Edit {
    Prio(u8),
    Kind(u8),
    Archive(bool),
    Who(String),
    Due(String),
    Points(u32),
    Parent(u32),
    Label(usize, bool),
}
#[derive(Clone, Copy)]
enum ColOp {
    Left,
    Right,
    Delete,
    Fold,
    SortPrio,
    SortDue,
}

// The last delete. Undo takes the newest step of every board's history, so it is offered only while nothing has changed since.
struct Deleted {
    after: Doc,
    what: String,
}
pub struct Board {
    doc: Doc,
    seen: Doc,
    rev: u64,
    open: Vec<usize>,
    active: usize,
    split: Option<usize>,
    pb: usize,
    picked: Vec<u32>,
    drag: Option<(usize, u32)>,
    filter: String,
    quick: Quick,
    view: View,
    group: u8,
    show: Show,
    sort: (usize, bool),
    month: (i32, u32),
    folded_lanes: HashSet<String>,
    roadmap: roadmap::Roadmap,
    new_check: String,
    new_label: String,
    new_sub: String,
    new_comment: String,
    quick_add: Option<(usize, usize, Option<String>, String)>,
    edit_md: bool,
    /// The card panel was brought up for the picked cards: once the user closes it, they are let go.
    panel_up: bool,
    props: panel::Props,
    imgs: HashMap<u32, Img>,
    pic: Option<u32>,
    settings: Option<usize>,
    confirm_del: Option<usize>,
    deleted: Option<Deleted>,
    todo: Vec<&'static str>,
    /// The format picked in the Export card: the id of the action that writes it.
    export_format: &'static str,
    live: HashMap<String, Live>,
    live_poll: Option<Instant>,
    live_target: Option<usize>,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Board::fresh())
}

use crate::ui::egui_util::rgb;
use card::{card_menu, card_ui};
use marks::{AVATAR, avatar, kind_badge, paint_avatar, paint_kind, paint_prio, prio_icon};
fn key(bd: &Bd, id: u32) -> String {
    format!("{}-{id}", bd.key)
}
fn calendar_days(start: &str, due: &str) -> Vec<String> {
    match (crate::util::time::is_date(start).then(|| days(start)).flatten(), crate::util::time::is_date(due).then(|| days(due)).flatten()) {
        (Some(a), Some(z)) if a <= z => (a.max(z - 61)..=z).map(ymd).collect(),
        (_, Some(_)) => vec![due.to_string()],
        (Some(_), None) => vec![start.to_string()],
        _ => vec![],
    }
}
use crate::util::time::{days, ymd};
fn is_late(due: &str, today: &str) -> bool {
    crate::util::time::is_date(due) && due < today
}
/// The colour of a due date: red only when it is late, quiet once the card is done.
fn due_ink(due: &str, today: &str, done: bool) -> Color32 {
    match (done, is_late(due, today)) {
        (true, _) => theme::TEXT_MUTED,
        (_, true) => theme::DANGER,
        _ => theme::TEXT_SECONDARY,
    }
}
fn find(bd: &Bd, id: u32) -> Option<(usize, usize)> {
    bd.columns.iter().enumerate().find_map(|(c, col)| col.cards.iter().position(|x| x.id == id).map(|i| (c, i)))
}
fn card(bd: &Bd, id: u32) -> Option<&Card> {
    find(bd, id).map(|(c, i)| &bd.columns[c].cards[i])
}
fn card_mut(bd: &mut Bd, id: u32) -> Option<&mut Card> {
    find(bd, id).map(|(c, i)| &mut bd.columns[c].cards[i])
}
fn blocked_set(bd: &Bd) -> HashSet<u32> {
    bd.columns
        .iter()
        .filter(|c| c.state < 3)
        .flat_map(|c| c.cards.iter())
        .filter(|c| !c.archived)
        .flat_map(|c| c.blocks.iter().copied())
        .collect()
}
fn label_text(bd: &Bd, c: &Card) -> String {
    c.labels.iter().filter_map(|l| bd.labels.get(*l).map(|x| x.0.clone())).collect::<Vec<_>>().join(" ")
}
fn state_for(name: &str) -> u8 {
    match name.to_lowercase().as_str() {
        "backlog" | "ideas" => 0,
        "doing" | "in progress" | "review" | "testing" => 2,
        "done" | "finished" | "shipped" => 3,
        "cancelled" | "canceled" | "dropped" => 4,
        _ => 1,
    }
}

struct Flt {
    text: String,
    q: Quick,
    today: String,
    soon: String,
}
fn shows(f: &Flt, bd: &Bd, col: &Column, c: &Card, blocked: &HashSet<u32>) -> bool {
    !c.archived && matches(f, bd, col, c, blocked)
}
// The search and the filters alone, so the Archive can use them too.
fn matches(f: &Flt, bd: &Bd, col: &Column, c: &Card, blocked: &HashSet<u32>) -> bool {
    let t = &f.text;
    if !t.is_empty()
        && !(c.title.to_lowercase().contains(t)
            || c.who.to_lowercase().contains(t)
            || c.text.to_lowercase().contains(t)
            || key(bd, c.id).to_lowercase() == *t
            || label_text(bd, c).to_lowercase().contains(t))
    {
        return false;
    }
    let q = &f.q;
    let open = col.state < 3;
    let dated = crate::util::time::is_date(&c.due);
    !(q.overdue && !(open && dated && c.due < f.today)
        || q.soon && !(open && dated && c.due >= f.today && c.due <= f.soon)
        || q.high && c.priority < 3
        || q.blocked && !blocked.contains(&c.id)
        || q.hide_done && !open
        || !q.who.is_empty() && !c.who.eq_ignore_ascii_case(&q.who)
        || q.kinds != 0 && q.kinds & (1 << c.kind.min(7)) == 0)
}

// Archived cards the search and filters let through, and how many they hide.
fn archived_rows<'a>(f: &Flt, bd: &'a Bd) -> (Vec<(&'a Column, &'a Card)>, usize) {
    let blocked = blocked_set(bd);
    let all: Vec<(&Column, &Card)> =
        bd.columns.iter().flat_map(|col| col.cards.iter().filter(|c| c.archived).map(move |c| (col, c))).collect();
    let n = all.len();
    let rows: Vec<_> = all.into_iter().filter(|(col, c)| matches(f, bd, col, c, &blocked)).collect();
    let hidden = n - rows.len();
    (rows, hidden)
}
// Why a column (or lane cell) shows nothing although it holds cards.
fn hidden_note(f: &Flt, bd: &Bd, col: &Column, lane: Option<(u8, &str)>, blocked: &HashSet<u32>) -> Option<String> {
    let here = col.cards.iter().filter(|c| !c.archived && lane.is_none_or(|(g, v)| lane_val(c, g) == v));
    let (shown, hidden) = here.fold((0, 0), |(s, h), c| if shows(f, bd, col, c, blocked) { (s + 1, h) } else { (s, h + 1) });
    if shown > 0 || hidden == 0 {
        return None;
    }
    if lane.is_some() {
        return Some(format!("{hidden} hidden"));
    }
    let mine = crate::team::load().mine().is_some_and(|m| m.name.eq_ignore_ascii_case(&f.q.who));
    Some(if mine { format!("None of yours ({hidden} hidden)") } else { format!("{hidden} hidden by filters") })
}
fn lane_val(c: &Card, g: u8) -> String {
    match g {
        1 => c.who.trim().to_string(),
        2 => c.priority.to_string(),
        3 => c.kind.to_string(),
        4 => c.parent.to_string(),
        5 => c.labels.first().map_or(String::new(), |l| l.to_string()),
        _ => String::new(),
    }
}
fn lane_name(bd: &Bd, g: u8, v: &str) -> String {
    let n = v.parse::<usize>().unwrap_or(0);
    match g {
        1 => {
            if v.is_empty() {
                "Unassigned".into()
            } else {
                v.to_string()
            }
        }
        2 => bd.prio_name(n as u8),
        3 => bd.kind_name(n as u8),
        4 => {
            if n == 0 {
                "No epic".into()
            } else {
                card(bd, n as u32).map_or("Removed card".into(), |c| format!("{}  {}", key(bd, c.id), c.title))
            }
        }
        5 => bd.labels.get(n).filter(|_| !v.is_empty()).map_or("No label".into(), |l| l.0.clone()),
        _ => String::new(),
    }
}
fn lane_sort(g: u8, v: &str) -> (i64, String) {
    let n = v.parse::<i64>().unwrap_or(0);
    match g {
        1 => (v.is_empty() as i64, v.to_lowercase()),
        2 => (-n, String::new()),
        4 => (if n == 0 { i64::MAX } else { n }, String::new()),
        5 => (if v.is_empty() { i64::MAX } else { n }, String::new()),
        _ => (n, String::new()),
    }
}
fn set_lane(c: &mut Card, g: u8, v: &str) {
    match g {
        1 => c.who = v.to_string(),
        2 => c.priority = v.parse::<u8>().unwrap_or(0).min(4),
        3 => c.kind = v.parse::<u8>().unwrap_or(0).min(KINDS.len() as u8 - 1),
        4 => {
            let p = v.parse().unwrap_or(0);
            if p != c.id {
                c.parent = p;
            }
        }
        5 => match v.parse::<usize>() {
            Ok(k) => {
                c.labels.retain(|x| *x != k);
                c.labels.insert(0, k);
            }
            Err(_) => c.labels.clear(),
        },
        _ => {}
    }
}

impl Board {
    fn fresh() -> Board {
        let (y, m, _) = crate::util::time::today();
        Board {
            doc: Doc::default(),
            seen: Doc::default(),
            rev: 0,
            open: vec![0],
            active: 0,
            split: None,
            pb: 0,
            picked: vec![],
            drag: None,
            filter: String::new(),
            quick: Quick::default(),
            view: View::Board,
            group: 0,
            show: Show::default(),
            sort: (0, false),
            month: (y, m),
            folded_lanes: HashSet::new(),
            new_check: String::new(),
            new_label: String::new(),
            new_sub: String::new(),
            new_comment: String::new(),
            quick_add: None,
            edit_md: false,
            panel_up: false,
            props: Default::default(),
            roadmap: Default::default(),
            imgs: HashMap::new(),
            pic: None,
            settings: None,
            confirm_del: None,
            deleted: None,
            todo: vec![],
            export_format: "",
            live: HashMap::new(),
            live_poll: None,
            live_target: None,
        }
    }
    fn focus(&self) -> Option<(usize, u32)> {
        self.picked.last().map(|id| (self.pb, *id))
    }
    fn picked_ids(&self) -> Vec<u32> {
        let Some(bd) = self.doc.boards.get(self.pb) else { return vec![] };
        self.picked.iter().copied().filter(|id| find(bd, *id).is_some()).collect()
    }
    fn click(&mut self, b: usize, id: u32, m: egui::Modifiers, order: &[u32]) {
        if b != self.pb {
            self.pb = b;
            self.picked.clear();
        }
        if m.command {
            if let Some(k) = self.picked.iter().position(|x| *x == id) {
                self.picked.remove(k);
            } else {
                self.picked.push(id);
            }
        } else if m.shift {
            if let (Some(a), Some(z)) =
                (self.picked.last().and_then(|s| order.iter().position(|q| q == s)), order.iter().position(|q| *q == id))
            {
                for q in &order[a.min(z)..=a.max(z)] {
                    if !self.picked.contains(q) {
                        self.picked.push(*q);
                    }
                }
                self.picked.retain(|x| *x != id);
                self.picked.push(id);
            } else {
                self.picked = vec![id];
            }
        } else {
            self.picked = vec![id];
        }
    }
    fn add_label(bd: &mut Bd, name: &str) -> Option<usize> {
        let n = name.trim();
        if n.is_empty() {
            return None;
        }
        if let Some(k) = bd.labels.iter().position(|l| l.0.eq_ignore_ascii_case(n)) {
            return Some(k);
        }
        bd.labels.push((n.to_string(), PALETTE[bd.labels.len() % PALETTE.len()]));
        Some(bd.labels.len() - 1)
    }
    fn add_image(&mut self, w: u32, h: u32, rgba: Vec<u8>) {
        let Some((b, id)) = self.focus().filter(|_| self.picked.len() == 1) else {
            notify(Level::Info, "Pick one card first, then paste or add its picture");
            return;
        };
        self.doc.next_img += 1;
        let im = self.doc.next_img;
        let png = crate::imgfmt::png(w, h, &rgba, image::ExtendedColorType::Rgba8).unwrap_or_default();
        self.imgs.insert(im, Img { png: Arc::new(png), rgba: Arc::new(rgba), w, h, tex: None });
        if let Some(c) = card_mut(&mut self.doc.boards[b], id) {
            c.images.push(im);
        }
    }
    fn tex(&mut self, ctx: &egui::Context, id: u32) {
        if let Some(s) = self.imgs.get_mut(&id) {
            if s.tex.is_none() {
                s.tex = Some(crate::ui::texture::upload(
                    ctx,
                    format!("board_{id}"),
                    [s.w as usize, s.h as usize],
                    &s.rgba,
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
    }
    fn flt(&self) -> Flt {
        let today = today_s();
        Flt { text: self.filter.trim().to_lowercase(), q: self.quick.clone(), soon: shift(&today, 7), today }
    }
    fn new_card(&mut self, b: usize, col: usize, title: &str, parent: u32, lane: Option<&str>) -> u32 {
        let g = self.group;
        let bd = &mut self.doc.boards[b];
        let col = col.min(bd.columns.len().saturating_sub(1));
        if bd.columns.is_empty() {
            bd.columns.push(Column::default());
        }
        bd.next_id += 1;
        let id = bd.next_id;
        let t = today_s();
        let made = match crate::team::load().mine() {
            Some(me) => format!("Created by {}", me.name),
            None => "Created".to_string(),
        };
        let mut c = Card { id, title: title.to_string(), parent, created: t.clone(), log: vec![(t, made)], ..Card::default() };
        if let Some(l) = lane {
            set_lane(&mut c, g, l);
        }
        bd.columns[col].cards.push(c);
        id
    }
    /// Moves the picked cards to column `col`. Those that are in it stay where they stand, and all stay picked.
    fn set_status(&mut self, col: usize) {
        let (b, picked) = (self.pb, self.picked_ids());
        let Some(bd) = self.doc.boards.get(b) else { return };
        let moving: Vec<u32> = picked.iter().copied().filter(|id| find(bd, *id).is_some_and(|at| at.0 != col)).collect();
        self.move_cards(b, &moving, b, col, None, None);
        self.picked = picked;
    }
    fn move_cards(&mut self, b: usize, ids: &[u32], to: usize, col: usize, before: Option<u32>, lane: Option<&str>) {
        if b >= self.doc.boards.len() || to >= self.doc.boards.len() || col >= self.doc.boards[to].columns.len() {
            return;
        }
        let order: Vec<u32> =
            self.doc.boards[b].columns.iter().flat_map(|c| c.cards.iter().map(|x| x.id)).filter(|id| ids.contains(id)).collect();
        if order.is_empty() {
            return;
        }
        let t = today_s();
        let g = self.group;
        let idx = before
            .and_then(|x| self.doc.boards[to].columns[col].cards.iter().position(|c| c.id == x))
            .unwrap_or(self.doc.boards[to].columns[col].cards.len());
        let at = if b == to {
            idx - self.doc.boards[to].columns[col].cards[..idx].iter().filter(|c| order.contains(&c.id)).count()
        } else {
            idx
        };
        let me = crate::team::load().mine().map(|m| m.name.clone()).filter(|_| !cfg!(test));
        let by = me.as_ref().map_or_else(String::new, |n| format!(" by {n}"));
        let mut moving = vec![];
        for id in &order {
            let Some((c, i)) = find(&self.doc.boards[b], *id) else { continue };
            let mut card = self.doc.boards[b].columns[c].cards.remove(i);
            let (from_name, to_name) = (self.doc.boards[b].columns[c].name.clone(), self.doc.boards[to].columns[col].name.clone());
            if b != to {
                card.log.push((t.clone(), format!("Moved from board {} to {}", self.doc.boards[b].name, self.doc.boards[to].name)));
            } else if c != col {
                card.log.push((t.clone(), format!("{from_name} → {to_name}{by}")));
                if self.doc.boards[to].columns[col].state == 2
                    && card.who.trim().is_empty()
                    && let Some(me) = &me
                {
                    card.who = me.clone();
                }
            }
            if let Some(l) = lane {
                set_lane(&mut card, g, l);
            }
            moving.push(card);
        }
        if b != to {
            let names: Vec<(String, [u8; 3])> = self.doc.boards[b].labels.clone();
            for bd in [b] {
                for colm in &mut self.doc.boards[bd].columns {
                    for c in &mut colm.cards {
                        if order.contains(&c.parent) {
                            c.parent = 0;
                        }
                        c.blocks.retain(|x| !order.contains(x));
                    }
                }
            }
            for card in &mut moving {
                let tb = &mut self.doc.boards[to];
                tb.next_id += 1;
                card.id = tb.next_id;
                card.parent = 0;
                card.blocks.clear();
                let ls: Vec<usize> = card
                    .labels
                    .iter()
                    .filter_map(|l| names.get(*l))
                    .map(|(n, c)| {
                        let k = Board::add_label(tb, n);
                        if let Some(k) = k {
                            tb.labels[k].1 = *c;
                        }
                        k
                    })
                    .flatten()
                    .collect();
                card.labels = ls;
            }
        }
        let new_ids: Vec<u32> = moving.iter().map(|c| c.id).collect();
        let cards = &mut self.doc.boards[to].columns[col].cards;
        let at = at.min(cards.len());
        for (k, c) in moving.into_iter().enumerate() {
            cards.insert(at + k, c);
        }
        self.pb = to;
        self.picked = new_ids;
    }
    fn each(&mut self, e: Edit) {
        let ids = self.picked_ids();
        let b = self.pb;
        let t = today_s();
        for id in &ids {
            let Some(c) = card_mut(&mut self.doc.boards[b], *id) else { continue };
            match &e {
                Edit::Prio(p) => c.priority = *p,
                Edit::Kind(k) => c.kind = *k,
                Edit::Archive(a) => {
                    c.archived = *a;
                    c.log.push((t.clone(), if *a { "Archived" } else { "Restored" }.into()));
                }
                Edit::Who(w) => c.who = w.clone(),
                Edit::Due(d) => c.due = d.clone(),
                Edit::Points(p) => c.points = *p,
                Edit::Parent(p) => {
                    if *p != c.id {
                        c.parent = *p
                    }
                }
                Edit::Label(k, on) => {
                    if *on {
                        if !c.labels.contains(k) {
                            c.labels.push(*k);
                        }
                    } else {
                        c.labels.retain(|x| x != k);
                    }
                }
            }
        }
        if matches!(e, Edit::Archive(true)) {
            self.picked.clear();
        }
    }
    fn delete_and_offer_undo(&mut self, b: usize, ids: &[u32]) {
        let Some(bd) = self.doc.boards.get(b) else { return };
        let gone: Vec<&Card> = ids.iter().filter_map(|id| card(bd, *id)).collect();
        let what = match gone.as_slice() {
            [] => return,
            [c] => format!("Deleted “{}”", c.title),
            many => crate::util::text::pl(format!("Deleted {} card(s)", many.len())),
        };
        self.delete_cards(b, ids);
        self.deleted = Some(Deleted { after: self.doc.clone(), what });
    }
    // A new card must be seen: it takes the filtered owner, and filters that would still hide it go off.
    fn fit_filter(&mut self, b: usize, id: u32) {
        if !self.quick.who.is_empty() {
            let who = self.quick.who.clone();
            if let Some(c) = card_mut(&mut self.doc.boards[b], id) {
                c.who = who;
            }
        }
        let f = self.flt();
        let bd = &self.doc.boards[b];
        let blocked = blocked_set(bd);
        let hidden = find(bd, id).is_some_and(|(ci, k)| !shows(&f, bd, &bd.columns[ci], &bd.columns[ci].cards[k], &blocked));
        if hidden {
            self.quick = Quick::default();
            self.filter.clear();
            notify(Level::Info, "Filters cleared so the new card shows");
        }
    }
    fn delete_cards(&mut self, b: usize, ids: &[u32]) {
        let Some(bd) = self.doc.boards.get_mut(b) else { return };
        for col in &mut bd.columns {
            col.cards.retain(|c| {
                let gone = ids.contains(&c.id);
                gone.then(|| {
                    for i in &c.images {
                        self.imgs.remove(i);
                    }
                });
                !gone
            });
            for c in &mut col.cards {
                if ids.contains(&c.parent) {
                    c.parent = 0;
                }
                c.blocks.retain(|x| !ids.contains(x));
            }
        }
        self.picked.retain(|x| !ids.contains(x));
    }
    fn duplicate(&mut self) {
        let b = self.pb;
        let ids = self.picked_ids();
        let mut out = vec![];
        for id in ids {
            let Some((c, i)) = find(&self.doc.boards[b], id) else { continue };
            let mut n = self.doc.boards[b].columns[c].cards[i].clone();
            self.doc.boards[b].next_id += 1;
            n.id = self.doc.boards[b].next_id;
            n.title = format!("{} (copy)", n.title);
            n.comments.clear();
            n.log = vec![(today_s(), format!("Copied from {}", key(&self.doc.boards[b], id)))];
            n.images = n
                .images
                .iter()
                .filter_map(|im| {
                    let m = self.imgs.get(im)?;
                    let x = Img { png: m.png.clone(), rgba: m.rgba.clone(), w: m.w, h: m.h, tex: None };
                    self.doc.next_img += 1;
                    self.imgs.insert(self.doc.next_img, x);
                    Some(self.doc.next_img)
                })
                .collect();
            out.push(n.id);
            self.doc.boards[b].columns[c].cards.insert(i + 1, n);
        }
        if !out.is_empty() {
            self.picked = out;
        }
    }
    fn new_board(&mut self, from: Option<usize>) {
        let mut bd = match from {
            Some(k) => {
                let mut x = self.doc.boards[k].clone();
                x.name = format!("{} copy", x.name);
                x.link.clear();
                for col in &mut x.columns {
                    for c in &mut col.cards {
                        c.images.clear();
                    }
                }
                x
            }
            None => Bd { name: format!("Board {}", self.doc.boards.len() + 1), ..Bd::default() },
        };
        if from.is_none() {
            let n = self.doc.boards.len();
            bd.color = PALETTE[(n * 5 + 7) % PALETTE.len()];
            bd.icon = marks::ICONS[(n * 7) % marks::ICONS.len()].0.to_string();
            bd.key = format!("B{}", n + 1);
        }
        self.doc.boards.push(bd);
        let k = self.doc.boards.len() - 1;
        self.open.push(k);
        self.active = k;
        if from.is_none() {
            self.settings = Some(k);
        }
    }
    /// A table of tasks becomes a board: the status column makes the columns, the task column makes the cards, every other column goes into the card text.
    fn import_csv(&mut self, text: &str, sep: char, name: &str) -> bool {
        let rows = crate::formats::csv::parse_csv(text, sep);
        let Some(head) = rows.first() else { return false };
        let find = |keys: &[&str]| head.iter().position(|h| keys.iter().any(|k| h.trim().eq_ignore_ascii_case(k)));
        let Some(title_col) = find(&["task", "title", "name", "card", "item", "summary"]).or(Some(0)) else { return false };
        let status_col = find(&["status", "state", "column", "stage", "list"]);
        let who_col = find(&["who", "owner", "assignee", "assigned"]);
        let due_col = find(&["due", "date", "deadline"]);
        if rows.len() < 2 {
            return false;
        }
        let state_of = |n: &str| match n.trim().to_lowercase().as_str() {
            "backlog" | "idea" | "ideas" => 0u8,
            "doing" | "in progress" | "wip" | "started" | "review" => 2,
            "done" | "finished" | "complete" | "completed" | "shipped" => 3,
            _ => 1,
        };
        let mut bd = Bd { name: name.to_string(), columns: vec![], ..Bd::default() };
        let n = self.doc.boards.len();
        bd.color = PALETTE[(n * 5 + 7) % PALETTE.len()];
        bd.icon = marks::ICONS[(n * 7) % marks::ICONS.len()].0.to_string();
        bd.key = format!("B{}", n + 1);
        for r in &rows[1..] {
            let title = r.get(title_col).map(|t| t.trim().to_string()).unwrap_or_default();
            if title.is_empty() {
                continue;
            }
            let status =
                status_col.and_then(|c| r.get(c)).map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| "To do".into());
            let ci = match bd.columns.iter().position(|c| c.name.eq_ignore_ascii_case(&status)) {
                Some(i) => i,
                None => {
                    let st = state_of(&status);
                    let color = [[130, 120, 112], [92, 160, 232], [232, 180, 80], [130, 196, 100]][st as usize];
                    bd.columns.push(Column { name: status.clone(), state: st, color, ..Column::default() });
                    bd.columns.len() - 1
                }
            };
            bd.next_id += 1;
            let t = today_s();
            let extra: Vec<String> = head
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != title_col && Some(*i) != status_col && Some(*i) != who_col && Some(*i) != due_col)
                .filter_map(|(i, h)| r.get(i).filter(|v| !v.trim().is_empty()).map(|v| format!("{}: {}", h.trim(), v.trim())))
                .collect();
            bd.columns[ci].cards.push(Card {
                id: bd.next_id,
                title,
                text: extra.join("\n"),
                who: who_col.and_then(|c| r.get(c)).cloned().unwrap_or_default(),
                due: due_col.and_then(|c| r.get(c)).cloned().unwrap_or_default(),
                created: t.clone(),
                log: vec![(t, "Imported".into())],
                ..Card::default()
            });
        }
        if bd.columns.is_empty() {
            return false;
        }
        self.doc.boards.push(bd);
        let k = self.doc.boards.len() - 1;
        self.open.push(k);
        self.active = k;
        true
    }
    fn delete_board(&mut self, k: usize) {
        if self.doc.boards.len() <= 1 || k >= self.doc.boards.len() {
            return;
        }
        let ids: Vec<u32> = self.doc.boards[k].columns.iter().flat_map(|c| c.cards.iter()).flat_map(|c| c.images.iter().copied()).collect();
        for i in ids {
            self.imgs.remove(&i);
        }
        self.doc.boards.remove(k);
        let fix = |x: usize| if x > k { x - 1 } else { x };
        self.open = self.open.iter().filter(|x| **x != k).map(|x| fix(*x)).collect();
        if self.open.is_empty() {
            self.open.push(0);
        }
        self.active = if self.active == k { self.open[0] } else { fix(self.active) };
        self.split = self.split.filter(|s| *s != k).map(fix);
        if self.pb == k {
            self.picked.clear();
        }
        self.pb = fix(self.pb);
    }
    fn import(&mut self, e: &HashMap<String, Vec<u8>>) -> usize {
        let get = |n: &str| e.get(n).or_else(|| e.get(&format!("board/{n}")));
        let doc = match get("boards.json").and_then(|b| crate::project::parse::<Doc>(b)) {
            Some(d) => d,
            None => match get("board.json").and_then(|b| crate::project::parse::<Legacy>(b)) {
                Some(l) => migrate(l),
                None => return 0,
            },
        };
        let n = doc.boards.len();
        for mut bd in doc.boards {
            for col in &mut bd.columns {
                for c in &mut col.cards {
                    c.images = c
                        .images
                        .iter()
                        .filter_map(|im| {
                            let png = get(&format!("img/{im}.png"))?;
                            let (w, h, px) = crate::imgfmt::decode_rgba(png)?;
                            self.doc.next_img += 1;
                            self.imgs.insert(self.doc.next_img, Img { png: Arc::new(png.clone()), rgba: Arc::new(px), w, h, tex: None });
                            Some(self.doc.next_img)
                        })
                        .collect();
                }
            }
            self.doc.boards.push(bd);
            let k = self.doc.boards.len() - 1;
            self.open.push(k);
            self.active = k;
        }
        n
    }
    fn board_entries(&self, ks: &[usize]) -> Vec<(String, Vec<u8>)> {
        self.entries_of(ks, false)
    }
    fn entries_of(&self, ks: &[usize], keep_link: bool) -> Vec<(String, Vec<u8>)> {
        let mut doc =
            Doc { v: 2, boards: ks.iter().filter_map(|k| self.doc.boards.get(*k).cloned()).collect(), next_img: self.doc.next_img };
        if !keep_link {
            for bd in &mut doc.boards {
                bd.link.clear();
            }
        }
        let mut v = vec![("boards.json".to_string(), serde_json::to_vec(&doc).unwrap_or_default())];
        for bd in &doc.boards {
            for col in &bd.columns {
                for c in &col.cards {
                    for id in &c.images {
                        if let Some(m) = self.imgs.get(id) {
                            v.push((format!("img/{id}.png"), (*m.png).clone()));
                        }
                    }
                }
            }
        }
        v
    }
    fn live_json(&self, k: usize) -> Vec<u8> {
        serde_json::to_vec(&self.doc.boards[k]).unwrap_or_default()
    }
    fn live_load(&mut self, k: usize, e: &HashMap<String, Vec<u8>>) -> bool {
        let get = |n: &str| e.get(n).or_else(|| e.get(&format!("board/{n}")));
        let Some(mut doc) = get("boards.json").and_then(|b| crate::project::parse::<Doc>(b)) else { return false };
        repair(&mut doc);
        let Some(mut bd) = doc.boards.into_iter().next() else { return false };
        let old: Vec<u32> = self.doc.boards[k].columns.iter().flat_map(|c| c.cards.iter()).flat_map(|c| c.images.iter().copied()).collect();
        for i in old {
            self.imgs.remove(&i);
        }
        for col in &mut bd.columns {
            for c in &mut col.cards {
                c.images = c
                    .images
                    .iter()
                    .filter_map(|im| {
                        let png = get(&format!("img/{im}.png"))?;
                        let (w, h, px) = crate::imgfmt::decode_rgba(png)?;
                        self.doc.next_img += 1;
                        self.imgs.insert(self.doc.next_img, Img { png: Arc::new(png.clone()), rgba: Arc::new(px), w, h, tex: None });
                        Some(self.doc.next_img)
                    })
                    .collect();
            }
        }
        bd.link = self.doc.boards[k].link.clone();
        self.doc.boards[k] = bd;
        true
    }
    fn live_sync(&mut self, ctx: &egui::Context) {
        if self.doc.boards.iter().all(|b| b.link.is_empty()) {
            return;
        }
        let every = Duration::from_millis(700);
        ctx.request_repaint_after(every);
        if self.live_poll.is_some_and(|t| t.elapsed() < every) {
            return;
        }
        self.live_poll = Some(Instant::now());
        for k in 0..self.doc.boards.len() {
            let link = self.doc.boards[k].link.clone();
            if link.is_empty() {
                continue;
            }
            let path = std::path::PathBuf::from(&link);
            let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            let known = self.live.get(&link).map(|l| l.mtime);
            if mtime.is_some() && known != Some(mtime) {
                let Ok(e) = crate::project::load_doc(&path) else { continue };
                if self.live_load(k, &e) {
                    if known.is_some() {
                        notify(
                            Level::Info,
                            format!(
                                "Board {} updated from {}",
                                self.doc.boards[k].name,
                                path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
                            ),
                        );
                    }
                } else {
                    notify(
                        Level::Warn,
                        format!("Couldn't read the board in {}; fix the file or change the board here to overwrite it", path.display()),
                    );
                }
                let bytes = self.live_json(k);
                self.live.insert(link, Live { mtime, bytes });
                continue;
            }
            let bytes = self.live_json(k);
            if known.is_none() || self.live.get(&link).is_some_and(|l| l.bytes != bytes) {
                let entries: Vec<(String, Vec<u8>)> =
                    self.entries_of(&[k], false).into_iter().map(|(n, v)| (format!("board/{n}"), v)).collect();
                match crate::project::save_doc(&path, &entries) {
                    Ok(()) => {
                        let m2 = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                        self.live.insert(link, Live { mtime: m2, bytes });
                    }
                    Err(e) => {
                        notify(Level::Warn, format!("Couldn't write {}: {e}", path.display()));
                        self.live.insert(link, Live { mtime: known.flatten(), bytes });
                    }
                }
            }
        }
    }
    fn csv(&self, b: usize) -> String {
        let bd = &self.doc.boards[b];
        let mut rows = vec![
            [
                "Key",
                "Type",
                "Title",
                "Status",
                "Priority",
                "Estimate",
                "Labels",
                "Owner",
                "Start",
                "Due",
                "Checklist",
                "Parent",
                "Archived",
                "Notes",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>(),
        ];
        for col in &bd.columns {
            for c in &col.cards {
                rows.push(vec![
                    key(bd, c.id),
                    bd.kind_name(c.kind),
                    c.title.clone(),
                    col.name.clone(),
                    bd.prio_name(c.priority),
                    if c.points > 0 { c.points.to_string() } else { String::new() },
                    label_text(bd, c),
                    c.who.clone(),
                    c.start.clone(),
                    c.due.clone(),
                    if c.checks.is_empty() {
                        String::new()
                    } else {
                        format!("{}/{}", c.checks.iter().filter(|k| k.0).count(), c.checks.len())
                    },
                    if c.parent > 0 { key(bd, c.parent) } else { String::new() },
                    if c.archived { "yes".into() } else { String::new() },
                    c.text.clone(),
                ]);
            }
        }
        write_csv(&rows)
    }
    fn run(&mut self, what: &str) {
        let b = self.active.min(self.doc.boards.len() - 1);
        match what {
            "column" => self.doc.boards[b].columns.push(Column::default()),
            "card" => {
                let col = self.focus().filter(|f| f.0 == b).and_then(|(_, id)| find(&self.doc.boards[b], id)).map_or(0, |p| p.0);
                if self.view == View::Board && self.group == 0 {
                    // Type the title where the card will stand.
                    if let Some(c) = self.doc.boards[b].columns.get_mut(col) {
                        c.folded = false;
                    }
                    self.quick_add = Some((b, col, None, String::new()));
                } else {
                    let id = self.new_card(b, col, "New card", 0, None);
                    self.fit_filter(b, id);
                    self.pb = b;
                    self.picked = vec![id];
                }
            }
            "split" => self.split = if self.split.is_some() { None } else { self.open.iter().copied().find(|x| *x != b) },
            "board" => self.new_board(None),
            "dupboard" => self.new_board(Some(b)),
            "settings" => self.settings = Some(b),
            "delete" => {
                let ids = self.picked_ids();
                self.delete_and_offer_undo(self.pb, &ids);
            }
            "dup" => self.duplicate(),
            "paste" => match arboard::Clipboard::new().and_then(|mut c| c.get_image()) {
                Ok(i) => {
                    let (w, h) = (i.width as u32, i.height as u32);
                    self.add_image(w, h, i.bytes.into_owned());
                }
                Err(_) => notify(Level::Info, "There is no picture on the clipboard"),
            },
            "image" => crate::ui::files::pick_many("board_imgs", || {
                crate::ui::files::Dialog::new().set_title("Pictures for this card").add_filter("Pictures", &crate::imgfmt::EXTS)
            }),
            "import" => crate::ui::files::pick_many("board_import", || {
                crate::ui::files::Dialog::new().set_title("Open boards from another file").add_filter("Kiln board", &["kboard", "kiln"])
            }),
            "exportboard" => {
                let e: Vec<(String, Vec<u8>)> = self.board_entries(&[b]).into_iter().map(|(k, v)| (format!("board/{k}"), v)).collect();
                let name = format!("{}.kboard", self.doc.boards[b].name);
                crate::ui::files::save(
                    move || {
                        crate::ui::files::Dialog::new()
                            .set_title("Save this board as its own file")
                            .add_filter("Kiln board", &["kboard"])
                            .set_file_name(name)
                    },
                    move |p| {
                        crate::project::save_doc(p, &e)
                            .map(|_| format!("Saved {}", p.display()))
                            .map_err(|e| e.to_string())
                            .map_err(anyhow::Error::msg)
                    },
                );
            }
            "livesave" => {
                self.live_target = Some(b);
                let name = format!("{}.kboard", self.doc.boards[b].name);
                crate::ui::files::ask_save("board_live_new", move || {
                    crate::ui::files::Dialog::new()
                        .set_title("Keep this board in a file that stays live")
                        .add_filter("Kiln board", &["kboard"])
                        .set_file_name(name)
                });
            }
            "liveopen" => crate::ui::files::pick("board_live_open", || {
                crate::ui::files::Dialog::new().set_title("Open a board file and keep it live").add_filter("Kiln board", &["kboard"])
            }),
            "liveoff" => {
                let l = std::mem::take(&mut self.doc.boards[b].link);
                self.live.remove(&l);
            }
            "selall" => {
                let f = &self.flt();
                let bd = &self.doc.boards[b];
                let bl = &blocked_set(bd);
                self.picked =
                    bd.columns.iter().flat_map(|col| col.cards.iter().filter(move |c| shows(f, bd, col, c, bl)).map(|c| c.id)).collect();
                self.pb = b;
            }
            "csv" => {
                let bytes = self.csv(b).into_bytes();
                let name = format!("{}.csv", self.doc.boards[b].name);
                crate::ui::files::save_bytes(
                    move || {
                        crate::ui::files::Dialog::new()
                            .set_title("Export this board's cards as CSV")
                            .add_filter("CSV", &["csv"])
                            .set_file_name(name)
                    },
                    bytes,
                );
            }
            "nextboard" => {
                if let Some(k) = self.open.iter().position(|x| *x == self.active) {
                    self.active = self.open[(k + 1) % self.open.len()];
                }
            }
            _ => {}
        }
    }
    fn apply(&mut self, acts: Vec<Act>, ctx: &egui::Context) {
        for a in acts {
            match a {
                Act::Pick(b, id, m, order) => self.click(b, id, m, &order),
                Act::PickIfNot(b, id) => {
                    if !(self.pb == b && self.picked.contains(&id)) {
                        self.pb = b;
                        self.picked = vec![id];
                    }
                }
                Act::Drag(b, id) => {
                    if !(self.pb == b && self.picked.contains(&id)) {
                        self.pb = b;
                        self.picked = vec![id];
                    }
                    self.drag = Some((b, id));
                }
                Act::Open(b, id) => {
                    self.pb = b;
                    self.picked = vec![id];
                    if !self.open.contains(&b) {
                        self.open.push(b);
                    }
                    if self.split != Some(b) {
                        self.active = b;
                    }
                }
                Act::Move { b, ids, to, col, before, lane } => {
                    let (b, ids) = if ids.is_empty() { (self.pb, self.picked_ids()) } else { (b, ids) };
                    self.move_cards(b, &ids, to, col, before, lane.as_deref());
                }
                Act::New { b, col, title, parent, lane } => {
                    let id = self.new_card(b, col, &title, parent, lane.as_deref());
                    if parent == 0 {
                        self.fit_filter(b, id);
                        self.pb = b;
                        self.picked = vec![id];
                    }
                }
                Act::Each(e) => self.each(e),
                Act::Status(col) => self.set_status(col),
                Act::Large => docks::toggle_large(ctx),
                Act::Link(b, from, to, on) => {
                    if let Some(c) = card_mut(&mut self.doc.boards[b], from) {
                        if on {
                            if from != to && !c.blocks.contains(&to) {
                                c.blocks.push(to);
                            }
                        } else {
                            c.blocks.retain(|x| *x != to);
                        }
                    }
                }
                Act::Due(b, ids, d) => {
                    for id in ids {
                        if let Some(c) = card_mut(&mut self.doc.boards[b], id) {
                            c.due = d.clone();
                        }
                    }
                }
                Act::ColOp(b, ci, op) => {
                    let bd = &mut self.doc.boards[b];
                    if ci >= bd.columns.len() {
                        continue;
                    }
                    match op {
                        ColOp::Left => {
                            if ci > 0 {
                                bd.columns.swap(ci, ci - 1)
                            }
                        }
                        ColOp::Right => {
                            if ci + 1 < bd.columns.len() {
                                bd.columns.swap(ci, ci + 1)
                            }
                        }
                        ColOp::Fold => bd.columns[ci].folded = !bd.columns[ci].folded,
                        ColOp::Delete => {
                            if bd.columns.len() > 1 {
                                let cards = bd.columns.remove(ci).cards;
                                let to = ci.min(bd.columns.len() - 1);
                                bd.columns[to].cards.extend(cards);
                            }
                        }
                        ColOp::SortPrio => bd.columns[ci].cards.sort_by(|a, b| b.priority.cmp(&a.priority)),
                        ColOp::SortDue => {
                            bd.columns[ci].cards.sort_by_key(|c| if c.due.is_empty() { "9999".to_string() } else { c.due.clone() })
                        }
                    }
                }
                Act::Cmd("open") => {}
                Act::Cmd("copykey") => {
                    let bd = &self.doc.boards[self.pb];
                    let t: Vec<String> =
                        self.picked_ids().iter().filter_map(|id| card(bd, *id).map(|c| format!("{} {}", key(bd, c.id), c.title))).collect();
                    ctx.copy_text(t.join("\n"));
                    notify(Level::Info, "Copied");
                }
                Act::Cmd(c) => self.run(c),
            }
        }
    }

    /// The picture that was clicked, over the middle of the board and no larger than it.
    fn picture_window(&mut self, ctx: &egui::Context, room: Rect) {
        let Some(id) = self.pic else { return };
        let mut open = true;
        match self.imgs.get(&id).and_then(|m| m.tex.clone()) {
            Some(t) => {
                window::Window::new("Picture")
                    // One for each picture: a window keeps the size it opened with.
                    .id(egui::Id::unique(("board_picture", id)))
                    .open(&mut open)
                    .collapsible(false)
                    .default_size(picture_size(t.size_vec2(), room.size()))
                    .pivot(egui::Align2::CENTER_CENTER)
                    .default_pos(room.center())
                    .constrain_to(room)
                    .show(ctx, |ui| {
                        ui.centered_and_justified(|ui| ui.add(egui::Image::new(&t).shrink_to_fit()));
                    });
            }
            None => open = false,
        }
        if !open {
            self.pic = None;
        }
    }
    fn settings_window(&mut self, ctx: &egui::Context) {
        let Some(k) = self.settings.filter(|k| *k < self.doc.boards.len()) else {
            self.settings = None;
            return;
        };
        let mut open = true;
        let mut del_label = None;
        let mut del_board = false;
        let n_boards = self.doc.boards.len();
        let screen = ctx.content_rect();
        let shown = window::Window::new("Board settings")
            .id(egui::Id::unique("board_settings"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(screen.center());
        shown.show(ctx, |ui| {
            ui.set_width(theme::fit_width(ui.ctx(), 470.0));
            let bd = &mut self.doc.boards[k];
            egui::Grid::new("board_settings").num_columns(2).spacing(vec2(10.0, 8.0)).show(ui, |ui| {
                ui.label("Name");
                ui.add(crate::theme::kit::TextEdit::singleline(&mut bd.name).desired_width(220.0));
                ui.end_row();
                ui.label("Key");
                ui.horizontal(|ui| {
                    let mut kk = bd.key.clone();
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut kk).desired_width(70.0));
                    bd.key = kk.chars().filter(|c| c.is_ascii_alphanumeric()).take(6).collect::<String>().to_uppercase();
                    if bd.key.is_empty() {
                        bd.key = "K".into();
                    }
                    ui.label(egui::RichText::new(format!("cards read {}-1, {}-2 …", bd.key, bd.key)).small().color(theme::TEXT_MUTED));
                });
                ui.end_row();
                ui.label("Icon");
                fields::board_icon(ui, bd);
                ui.end_row();
                ui.label("Colour");
                colour::choice(ui, &PALETTE, &mut bd.color);
                ui.end_row();
                if !bd.link.is_empty() {
                    ui.label("Live file");
                    ui.add_sized(
                        vec2(220.0, 0.0),
                        egui::Label::new(egui::RichText::new(bd.link.as_str()).small().color(theme::TEXT_MUTED)).wrap(),
                    );
                    ui.end_row();
                }
            });
            ui.separator();
            ui.label(
                egui::RichText::new("Labels")
                    .font(egui::FontId::new(crate::theme::text::SMALL, theme::semibold()))
                    .color(theme::TEXT_MUTED),
            );
            for (n, (name, col)) in bd.labels.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    crate::ui::colour::button(ui, col).on_hover_text("Pick any colour");
                    ui.add(crate::theme::kit::TextEdit::singleline(name).desired_width(200.0));
                    if crate::theme::icon_btn(ui, "close", "").on_hover_text("Delete this label from every card").clicked() {
                        del_label = Some(n);
                    }
                });
            }
            ui.horizontal(|ui| {
                let e = ui.add(
                    crate::theme::kit::TextEdit::singleline(&mut self.new_label).hint_text("New label, then Enter").desired_width(200.0),
                );
                if e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let n = std::mem::take(&mut self.new_label);
                    Board::add_label(bd, &n);
                }
            });
            ui.separator();
            ui.label(
                egui::RichText::new("Columns")
                    .font(egui::FontId::new(crate::theme::text::SMALL, theme::semibold()))
                    .color(theme::TEXT_MUTED),
            );
            let mut col_op: Option<(usize, i8)> = None;
            egui::Grid::new("board_cols").num_columns(6).spacing(vec2(8.0, 4.0)).show(ui, |ui| {
                let n_cols = bd.columns.len();
                for (ci, col) in bd.columns.iter_mut().enumerate() {
                    // A fixed size: a grid squeezes a field that only asks for a width down to one letter.
                    let size = vec2(130.0, ui.spacing().interact_size.y);
                    ui.add_sized(size, crate::theme::kit::TextEdit::singleline(&mut col.name));
                    crate::theme::kit::ComboBox::from_id_salt(("bcolstate", ci))
                        .selected_text(STATES[(col.state as usize).min(4)])
                        .width(100.0)
                        .show_ui(ui, |ui| {
                            for (s, t) in STATES.iter().enumerate() {
                                crate::theme::kit::selectable_value(ui, &mut col.state, s as u8, *t);
                            }
                        });
                    ui.add(
                        crate::theme::kit::DragValue::new(&mut col.wip)
                            .range(0..=99)
                            .custom_formatter(
                                |v, _| if v == 0.0 { "no limit".into() } else { crate::util::text::pl(format!("{v} card(s)")) },
                            )
                            .custom_parser(|s| s.trim_end_matches(" cards").trim().parse().ok().or(Some(0.0))),
                    )
                    .on_hover_text("WIP limit: the most cards this column should hold (0 = no limit)");
                    crate::ui::colour::button(ui, &mut col.color).on_hover_text("Pick any colour");
                    ui.horizontal(|ui| {
                        if ci > 0 && crate::theme::icon_btn(ui, "left", "").on_hover_text("Move left").clicked() {
                            col_op = Some((ci, -1));
                        }
                        if ci + 1 < n_cols && crate::theme::icon_btn(ui, "right", "").on_hover_text("Move right").clicked() {
                            col_op = Some((ci, 1));
                        }
                    });
                    if n_cols > 1
                        && crate::theme::icon_btn(ui, "close", "").on_hover_text("Delete column (cards move to its neighbour)").clicked()
                    {
                        col_op = Some((ci, 0));
                    }
                    ui.end_row();
                }
            });
            if crate::theme::btn(ui, "Add column").clicked() {
                bd.columns.push(Column::default());
            }
            match col_op {
                Some((ci, 0)) => {
                    let cards = bd.columns.remove(ci).cards;
                    let to = ci.min(bd.columns.len() - 1);
                    bd.columns[to].cards.extend(cards);
                }
                Some((ci, d)) => {
                    let to = (ci as i64 + d as i64) as usize;
                    bd.columns.swap(ci, to);
                }
                None => {}
            }
            ui.separator();
            ui.label(
                egui::RichText::new("Types").font(egui::FontId::new(crate::theme::text::SMALL, theme::semibold())).color(theme::TEXT_MUTED),
            );
            if bd.kinds.len() < KINDS.len() {
                bd.kinds.resize(KINDS.len(), String::new());
            }
            for k in 0..KINDS.len() {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(15.0, 15.0), egui::Sense::hover());
                    paint_kind(ui.painter(), r, k as u8);
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut bd.kinds[k]).hint_text(KINDS[k].0).desired_width(200.0));
                });
            }
            ui.separator();
            ui.label(
                egui::RichText::new("Priorities")
                    .font(egui::FontId::new(crate::theme::text::SMALL, theme::semibold()))
                    .color(theme::TEXT_MUTED),
            );
            if bd.prios.len() < PRIORITY.len() {
                bd.prios.resize(PRIORITY.len(), String::new());
            }
            for p in (0..PRIORITY.len()).rev() {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
                    paint_prio(ui.painter(), r, p as u8);
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut bd.prios[p]).hint_text(PRIORITY[p]).desired_width(200.0));
                });
            }
            ui.separator();
            window::footer(ui, |ui| {
                if n_boards > 1 {
                    if self.confirm_del == Some(k) {
                        if crate::theme::btn_any(ui, egui::RichText::new("Really delete this board and its cards?").color(theme::DANGER))
                            .clicked()
                        {
                            del_board = true;
                        }
                    } else if crate::theme::btn_any(ui, egui::RichText::new("Delete board…").color(theme::DANGER)).clicked() {
                        self.confirm_del = Some(k);
                    }
                }
            });
        });
        if let Some(l) = del_label {
            let bd = &mut self.doc.boards[k];
            bd.labels.remove(l);
            for col in &mut bd.columns {
                for c in &mut col.cards {
                    c.labels.retain(|x| *x != l);
                    for x in c.labels.iter_mut() {
                        if *x > l {
                            *x -= 1;
                        }
                    }
                }
            }
        }
        if del_board {
            self.delete_board(k);
            self.settings = None;
            self.confirm_del = None;
            return;
        }
        if !open {
            self.settings = None;
            self.confirm_del = None;
        }
    }
}

/// How large the window of a picture opens in `room`: the picture and its frame, all of it in view.
fn picture_size(picture: egui::Vec2, room: egui::Vec2) -> egui::Vec2 {
    let frame = vec2(theme::SPACE_XL, theme::SPACE_XL + theme::size::HEADER);
    let well = (room - frame - egui::Vec2::splat(2.0 * theme::SPACE_XL)).max(egui::Vec2::splat(1.0));
    crate::ui::list_view::fitted(picture, well) + frame
}

fn migrate(l: Legacy) -> Doc {
    let mut bd = Bd { name: "Board".into(), columns: l.columns, labels: l.labels, ..Bd::default() };
    let mut n = 0;
    for (k, col) in bd.columns.iter_mut().enumerate() {
        col.state = state_for(&col.name);
        col.color = [[130, 120, 112], [232, 180, 80], [168, 120, 220], [130, 196, 100], [92, 160, 232]][k % 5];
        for c in &mut col.cards {
            n += 1;
            c.id = n;
            c.priority = (c.priority + 1).min(3);
        }
    }
    bd.next_id = n;
    Doc { v: 2, boards: vec![bd], next_img: l.next_img }
}
fn repair(doc: &mut Doc) {
    if doc.boards.is_empty() {
        doc.boards.push(Bd::default());
    }
    for bd in &mut doc.boards {
        let mut seen = HashSet::new();
        let mut next = bd.columns.iter().flat_map(|c| c.cards.iter()).map(|c| c.id).max().unwrap_or(0).max(bd.next_id);
        for col in &mut bd.columns {
            for c in &mut col.cards {
                if c.id == 0 || !seen.insert(c.id) {
                    next += 1;
                    c.id = next;
                    seen.insert(next);
                }
            }
        }
        bd.next_id = next;
    }
}

impl Tab for Board {
    fn shell_undo(&self) -> bool {
        true
    }
    fn undo_entries(&self, cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        self.save_entries(cx).into_iter().filter(|e| e.0 != "view.json").collect()
    }
    fn undo_restore(&mut self, e: &HashMap<String, Vec<u8>>, cx: &mut TabCtx) {
        let (open, active, split, view, group, show, sort) =
            (self.open.clone(), self.active, self.split, self.view, self.group, self.show, self.sort);
        let (filter, folded) = (self.filter.clone(), self.folded_lanes.clone());
        let rev = self.rev;
        self.load_entries(e, cx);
        let boards = self.doc.boards.len();
        self.open = open.into_iter().filter(|b| *b < boards).collect();
        if self.open.is_empty() && boards > 0 {
            self.open.push(0);
        }
        self.active = if active < boards { active } else { 0 };
        self.split = split.filter(|b| *b < boards);
        self.view = view;
        self.group = group;
        self.show = show;
        self.sort = sort;
        self.filter = filter;
        self.folded_lanes = folded;
        self.rev = rev + 1;
    }
    fn id(&self) -> &'static str {
        actions::TAB
    }
    fn actions(&self) -> &'static [crate::ui::actions::Action] {
        &actions::ACTIONS
    }
    fn run(&mut self, action: &crate::ui::actions::Action, _cx: &mut TabCtx) {
        self.todo.push(action.id);
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let mut id = 0;
        let mut c = |t: &str, kind: u8, l: &[usize], due: &str, who: &str, pr: u8, pts: u32, ch: &[(bool, &str)]| {
            id += 1;
            Card {
                id,
                title: t.into(),
                kind,
                labels: l.to_vec(),
                due: due.into(),
                who: who.into(),
                priority: pr,
                points: pts,
                checks: ch.iter().map(|(d, s)| (*d, s.to_string())).collect(),
                ..Card::default()
            }
        };
        let cols = [
            vec![c("Chapter 3 route", 3, &[3], "", "Ash", 2, 0, &[]), c("Night version of the bar", 0, &[0], "", "", 0, 2, &[])],
            vec![
                c("Write chapter 3 branches", 2, &[3], "2026-12-02", "Ash", 2, 5, &[]),
                c("Sketch Mira's outfit variants", 0, &[0], "2026-11-28", "June", 2, 3, &[(false, "Casual"), (false, "Swimwear")]),
            ],
            vec![
                c(
                    "Rig Mira's idle loop",
                    0,
                    &[0],
                    "2026-11-20",
                    "June",
                    3,
                    8,
                    &[(true, "Bones"), (true, "Weights"), (false, "Breathing"), (false, "Blink")],
                ),
                c("Bedroom background, evening", 0, &[0], "2026-11-22", "Ash", 2, 3, &[]),
                c("Gallery unlock screen", 0, &[1], "", "Kit", 2, 5, &[(true, "Layout"), (false, "Save slots")]),
            ],
            vec![
                c("Footstep foley pass", 5, &[2], "2026-11-18", "Kit", 1, 2, &[(true, "Wood"), (true, "Carpet")]),
                c("Choice timer crashes on load", 1, &[1, 4], "2026-11-16", "Kit", 4, 3, &[]),
            ],
            vec![
                c("Main menu music loop", 0, &[2], "", "Ash", 2, 3, &[(true, "Mix"), (true, "Loop point")]),
                c("Prologue script", 2, &[3], "", "Ash", 2, 5, &[]),
            ],
        ];
        let bd = &mut self.doc.boards[0];
        bd.name = "Game".into();
        bd.icon = "🎮".into();
        for (col, cards) in bd.columns.iter_mut().zip(cols) {
            col.cards = cards;
        }
        bd.next_id = id;
        bd.columns[1].cards[0].parent = 1;
        bd.columns[2].cards[2].blocks = vec![9];
        bd.columns[1].cards[1].comments.push(Comment { date: today_s(), text: "Keep the palette warm".into() });
        let mut art = Bd { name: "Art".into(), key: "ART".into(), icon: "🎨".into(), color: PALETTE[0], ..Bd::default() };
        art.next_id = 1;
        art.columns[1].cards.push(Card { id: 1, title: "Key art".into(), priority: 3, ..Card::default() });
        self.doc.boards.push(art);
        self.open = vec![0, 1];
        self.pb = 0;
        self.picked = vec![3];
    }
    fn while_hidden(&mut self, ctx: &egui::Context) {
        self.live_sync(ctx);
    }
    fn menus(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.shell_menu(ui);
    }
    fn bar_end(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.export_card(ui);
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        for (kind, payload) in crate::modules::mailbox::take("board") {
            if kind != "card" {
                continue;
            }
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&payload) else { continue };
            let b = self.active.min(self.doc.boards.len() - 1);
            let label = v["label"].as_str().unwrap_or("").to_string();
            let id = self.new_card(b, 0, v["title"].as_str().unwrap_or("Card"), 0, None);
            let bd = &mut self.doc.boards[b];
            let l = bd.labels.iter().position(|l| !label.is_empty() && l.0 == label);
            if let Some(c) = card_mut(bd, id) {
                c.text = v["text"].as_str().unwrap_or("").to_string();
                c.labels = l.into_iter().collect();
                c.priority = match v["priority"].as_u64().unwrap_or(1) {
                    0 => 1,
                    1 => 2,
                    _ => 3,
                };
                if label == "Bug" {
                    c.kind = 1;
                }
                if let Some(d) = v["due"].as_str().filter(|d| crate::util::time::is_date(d)) {
                    c.due = d.to_string();
                }
                if let Some(k) = v["kind"].as_u64() {
                    c.kind = (k as u8).min(KINDS.len() as u8 - 1);
                }
                c.log = vec![(today_s(), format!("Sent from {}", v["from"].as_str().unwrap_or("Playtest")))];
            }
        }
        if let Some(p) = crate::ui::files::take("board_live_new") {
            let p = if p.extension().is_some() { p } else { p.with_extension("kboard") };
            let k = self.live_target.take().unwrap_or(self.active).min(self.doc.boards.len() - 1);
            let link = p.to_string_lossy().to_string();
            let mtime = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
            self.live.insert(link.clone(), Live { mtime, bytes: vec![] });
            self.doc.boards[k].link = link;
        }
        if let Some(p) = crate::ui::files::take("board_live_open") {
            match crate::project::load_doc(&p) {
                Ok(e) => {
                    let n = self.import(&e);
                    if n == 0 {
                        notify(Level::Warn, format!("No boards in {}", p.display()));
                    } else {
                        let k = self.doc.boards.len() - n;
                        let link = p.to_string_lossy().to_string();
                        self.doc.boards[k].link = link.clone();
                        self.active = k;
                        let mtime = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
                        let bytes = self.live_json(k);
                        self.live.insert(link, Live { mtime, bytes });
                        notify(Level::Success, format!("{} is live: changes here and in the file keep each other up to date", p.display()));
                    }
                }
                Err(e) => notify(Level::Warn, format!("Couldn't open {}: {e}", p.display())),
            }
        }
        if let Some(ps) = crate::ui::files::take_many("board_imgs") {
            for p in ps {
                match std::fs::read(&p).ok().and_then(|b| crate::imgfmt::decode_rgba(&b)) {
                    Some((w, h, px)) => self.add_image(w, h, px),
                    None => notify(Level::Warn, format!("Couldn't read {}", p.display())),
                }
            }
        }
        if let Some(ps) = crate::ui::files::take_many("board_import") {
            for p in ps {
                match crate::project::load_doc(&p) {
                    Ok(e) => {
                        let n = self.import(&e);
                        if n == 0 {
                            notify(Level::Warn, format!("No boards in {}", p.display()));
                        } else {
                            notify(Level::Success, format!("Opened {n} board{} from {}", if n == 1 { "" } else { "s" }, p.display()));
                        }
                    }
                    Err(e) => notify(Level::Error, format!("Couldn't open {}: {e}", p.display())),
                }
            }
        }
        let ids: Vec<u32> = self.imgs.keys().copied().collect();
        for id in ids {
            self.tex(&ctx, id);
        }
        let nb = self.doc.boards.len();
        self.open.retain(|b| *b < nb);
        self.open.dedup();
        if self.open.is_empty() {
            self.open.push(0);
        }
        if !self.open.contains(&self.active) {
            self.active = self.open[0];
        }
        self.split = self.split.filter(|s| *s < nb && *s != self.active && self.open.contains(s));
        if self.pb >= nb {
            self.pb = 0;
            self.picked.clear();
        }
        self.picked = self.picked_ids();
        let (paste_img, paste_key) = ctx.input(|i| {
            (
                i.events.iter().any(|e| matches!(e, egui::Event::PasteImage(_))),
                i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))) || i.modifiers.command && i.key_pressed(egui::Key::V),
            )
        });
        let typing = ctx.memory(|m| m.focused().is_some());
        if self.picked.len() == 1
            && (paste_img || paste_key && !typing)
            && arboard::Clipboard::new().and_then(|mut c| c.get_image()).is_ok()
        {
            self.todo.push("paste");
        }
        let mut acts: Vec<Act> = vec![];
        if typing {
            // Ctrl+D in a text field must not copy the card behind it.
            self.todo.retain(|t| *t != actions::DUPLICATE.id);
        }
        if let Some(at) = self.todo.iter().position(|t| *t == actions::FIND.id) {
            self.todo.remove(at);
            // The key that asked for the field is not text for it.
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(t) if t == "/")));
            ctx.memory_mut(|m| m.request_focus(egui::Id::unique(bars::SEARCH)));
        }
        let f = self.flt();
        // Escape stays Kiln's (`keymap::RESERVED`). What is open over the board closes on it first.
        let covered = self.pic.is_some() || self.settings.is_some() || egui::Popup::is_any_open(&ctx);
        self.picture_window(&ctx, ui.available_rect_before_wrap());
        self.settings_window(&ctx);
        self.live_sync(&ctx);
        self.top_bars(ui, &mut acts);
        self.status_bar(ui);
        // The filter's card takes the Esc that closes it.
        docks::filter(&docks::host(false)).show(&ctx, Default::default, |ui| self.filter_rows(ui));
        if !typing && !covered && theme::esc_pressed(&ctx) {
            self.picked.clear();
        }
        self.docks_ui(ui, &mut acts);
        if self.deleted.as_ref().is_some_and(|d| d.after != self.doc) {
            self.deleted = None;
        }
        if let Some(d) = &self.deleted {
            theme::edge_bar(ui, "board_deleted", false, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(theme::size::INSET);
                    // The button first, so a long title can't push it off the window.
                    if crate::theme::btn(ui, "Undo delete").on_hover_text("Bring back what was deleted (Ctrl+Z)").clicked() {
                        crate::modules::request_undo();
                        ui.ctx().request_repaint();
                    }
                    ui.add(egui::Label::new(&d.what).truncate());
                });
            });
        }
        let mut zones = vec![];
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(egui::Margin {
                left: theme::size::INSET as i8,
                right: theme::size::INSET as i8,
                top: 0,
                bottom: theme::size::INSET as i8,
            }))
            .show(ui, |ui| {
                let panes: Vec<usize> = std::iter::once(self.active.min(nb - 1)).chain(self.split).collect();
                let full = ui.available_rect_before_wrap();
                let gap = 12.0;
                let w = (full.width() - gap * (panes.len() - 1) as f32) / panes.len() as f32;
                for (k, &b) in panes.iter().enumerate() {
                    let r = Rect::from_min_size(pos2(full.min.x + k as f32 * (w + gap), full.min.y), vec2(w, full.height()));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
                        ui.set_clip_rect(r.expand(2.0).intersect(ui.clip_rect()));
                        if panes.len() > 1 {
                            let bd = &self.doc.boards[b];
                            ui.horizontal(|ui| {
                                marks::icon(ui, &bd.icon, rgb(bd.color));
                                ui.label(
                                    egui::RichText::new(&bd.name)
                                        .font(egui::FontId::new(crate::theme::text::BODY, theme::semibold()))
                                        .color(rgb(bd.color)),
                                );
                                if k == 1 && crate::theme::icon_btn(ui, "close", "").on_hover_text("Close the right side").clicked() {
                                    self.split = None;
                                }
                            });
                        }
                        // The columns' own heads stand right under the bar.
                        if self.view != View::Board {
                            ui.add_space(theme::size::GAP_S);
                        }
                        match self.view {
                            View::Board => self.board_view(ui, b, k, &f, &mut acts, &mut zones),
                            View::List => self.list_view(ui, b, k, &f, &mut acts),
                            View::Calendar => self.calendar_view(ui, b, k, &f, &mut acts, &mut zones),
                            View::Archive => self.archive_view(ui, b, k, &f, &mut acts),
                            View::Roadmap => self.roadmap_view(ui, b, k, &f, &mut acts),
                        }
                    });
                    if k == 0 && panes.len() > 1 {
                        ui.painter().line_segment(
                            [pos2(r.max.x + gap / 2.0, r.min.y), pos2(r.max.x + gap / 2.0, r.max.y)],
                            Stroke::new(1.0, theme::CONTROL),
                        );
                    }
                }
            });
        let (pointer, released) = ctx.input(|i| (i.pointer.interact_pos(), i.pointer.any_released()));
        if let (Some((fb, id)), Some(pos)) = (self.drag, pointer) {
            let ids = if self.pb == fb && self.picked.contains(&id) { self.picked_ids() } else { vec![id] };
            if let Some(c) = self.doc.boards.get(fb).and_then(|bd| card(bd, id)) {
                let t = if ids.len() > 1 { crate::util::text::pl(format!("{} card(s)", ids.len())) } else { c.title.clone() };
                let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("board_drag")));
                let g = p.layout_no_wrap(t, egui::FontId::proportional(crate::theme::text::BODY), theme::TEXT);
                let r = Rect::from_min_size(pos + vec2(12.0, 8.0), g.size() + vec2(18.0, 12.0));
                p.rect_filled(r, 6.0, theme::SELECTED);
                p.rect_stroke(r, 6.0, Stroke::new(1.0, theme::SELECTED_EDGE), egui::StrokeKind::Inside);
                p.galley(r.min + vec2(9.0, 6.0), g, theme::TEXT);
            }
            if released {
                if let Some(z) = zones.iter().find(|z| z.rect.contains(pos)) {
                    if let Some(d) = &z.day {
                        acts.push(Act::Due(fb, ids, d.clone()));
                    } else {
                        let before = z.cards.iter().find(|(y, _)| *y > pos.y).map(|c| c.1);
                        acts.push(Act::Move { b: fb, ids, to: z.b, col: z.col, before, lane: z.lane.clone() });
                    }
                }
            }
        }
        if released {
            self.drag = None;
        }
        let close = acts.iter().any(|a| matches!(a, Act::Cmd("close")));
        acts.retain(|a| !matches!(a, Act::Cmd("close")));
        self.apply(acts, &ctx);
        if close {
            self.picked.clear();
        }
        let todo: Vec<Act> = std::mem::take(&mut self.todo).into_iter().map(Act::Cmd).collect();
        if !todo.is_empty() {
            self.apply(todo, &ctx);
            ctx.request_repaint();
        }
        if self.doc != self.seen {
            self.rev += 1;
            self.seen = self.doc.clone();
        }
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.doc == Doc::default() {
            return vec![];
        }
        let all: Vec<usize> = (0..self.doc.boards.len()).collect();
        let mut v = self.entries_of(&all, true);
        v.push((
            "view.json".into(),
            serde_json::to_vec(&Open { open: self.open.clone(), active: self.active, split: self.split }).unwrap_or_default(),
        ));
        v
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = Board { rev, ..Board::fresh() };
        let mut doc = match e.get("boards.json").and_then(|b| crate::project::parse::<Doc>(b)) {
            Some(d) => d,
            None => e.get("board.json").and_then(|b| crate::project::parse::<Legacy>(b)).map(migrate).unwrap_or_default(),
        };
        repair(&mut doc);
        self.doc = doc;
        self.seen = self.doc.clone();
        for bd in &self.doc.boards {
            for col in &bd.columns {
                for c in &col.cards {
                    for id in &c.images {
                        if let Some(png) = e.get(&format!("img/{id}.png")) {
                            if let Some((w, h, px)) = crate::imgfmt::decode_rgba(png) {
                                self.imgs.insert(*id, Img { png: Arc::new(png.clone()), rgba: Arc::new(px), w, h, tex: None });
                            }
                        }
                    }
                }
            }
        }
        if let Some(o) = e.get("view.json").and_then(|b| serde_json::from_slice::<Open>(b).ok()) {
            self.open = o.open;
            self.active = o.active;
            self.split = o.split;
        }
        let nb = self.doc.boards.len();
        self.open.retain(|b| *b < nb);
        if self.open.is_empty() {
            self.open = vec![0];
        }
        if !self.open.contains(&self.active) {
            self.active = self.open[0];
        }
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = Board { rev, ..Board::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn open_path_active(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        let ext = p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
        if matches!(ext.as_str(), "csv" | "tsv") {
            let sep = if ext == "tsv" { '\t' } else { ',' };
            let name = p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Imported".into());
            return match std::fs::read_to_string(p) {
                Ok(t) => self.import_csv(&t, sep, &name),
                Err(_) => false,
            };
        }
        if !crate::imgfmt::is_ext(&ext) {
            return false;
        }
        let Some((w, h, px)) = std::fs::read(p).ok().and_then(|b| crate::imgfmt::decode_rgba(&b)) else {
            notify(Level::Warn, format!("Couldn't read {}", p.display()));
            return true;
        };
        if self.picked.len() != 1 {
            let b = self.active.min(self.doc.boards.len() - 1);
            let name = p.file_stem().map_or_else(|| "Picture".to_string(), |n| n.to_string_lossy().to_string());
            let id = self.new_card(b, 0, &name, 0, None);
            self.pb = b;
            self.picked = vec![id];
        }
        self.add_image(w, h, px);
        true
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/board/tabs/board/tests.rs"]
mod tests;
