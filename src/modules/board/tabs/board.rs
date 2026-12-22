use crate::formats::{csv::write_csv, md};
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
const ICONS: &[&str] = &[
    "📋", "🎨", "🎮", "🐞", "🔥", "⭐", "💡", "📌", "🚀", "🎵", "🎬", "📝", "🔧", "🔑", "🗺", "🏠", "🌲", "🎯", "📦", "💬", "🔒", "⚡", "❤",
    "🎭", "🖌", "🎹", "🎤", "📷", "🔬", "📅", "🏁", "🛠", "🗡", "🛡", "👾", "🌙", "☀", "🍀", "💎", "🐉", "👑", "🎲", "💭", "📚", "✨", "🎁",
    "🔔", "🏷", "⚙", "✏", "🔍", "📈", "🏰", "🌋", "🕯", "🪵", "🎪", "👻", "💀", "🌸", "🍺", "☕", "🐱", "🐺",
];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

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
    labels: bool,
    dates: bool,
    who: bool,
    points: bool,
    checks: bool,
    pics: bool,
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
    Move { b: usize, ids: Vec<u32>, to: usize, col: usize, before: Option<u32>, lane: Option<String> },
    New { b: usize, col: usize, title: String, parent: u32, lane: Option<String> },
    Each(Edit),
    Link(usize, u32, u32, bool),
    ColOp(usize, usize, ColOp),
    Cmd(&'static str),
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

// The last delete, offered back while its board has not changed since.
struct Deleted {
    b: usize,
    before: Bd,
    after: Bd,
    imgs: Vec<(u32, Img)>,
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
    bulk_who: String,
    bulk_due: String,
    imgs: HashMap<u32, Img>,
    pic: Option<u32>,
    settings: Option<usize>,
    confirm_del: Option<usize>,
    deleted: Option<Deleted>,
    todo: Vec<&'static str>,
    live: HashMap<String, Live>,
    live_poll: Option<Instant>,
    live_target: Option<usize>,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Board::fresh())
}

use crate::ui::egui_util::rgb;
const CARD_TAB: &[crate::ui::dock::PanelTab<'static>] =
    &[crate::ui::dock::PanelTab { glyph: "layers", name: "Card", colour: theme::GROUP_6 }];
const BULK_TAB: &[crate::ui::dock::PanelTab<'static>] =
    &[crate::ui::dock::PanelTab { glyph: "layers", name: "Picked cards", colour: theme::GROUP_2 }];

fn dock_spec(id: &'static str, tabs: &'static [crate::ui::dock::PanelTab<'static>]) -> crate::ui::dock::PanelSpec<'static> {
    crate::ui::dock::PanelSpec { id, tabs, active: 0, menu: false, fold: false, control_rows: 0, footer: false }
}

fn key(bd: &Bd, id: u32) -> String {
    format!("{}-{id}", bd.key)
}
fn describe_link(link: &str) -> (String, String, Option<&'static crate::suite::Module>) {
    if let Some(id) = link.strip_prefix("module:") {
        let m = crate::suite::module(id);
        return (format!("Open {}", m.map_or(id, |m| m.title)), "Opens the module".into(), m);
    }
    let path = std::path::Path::new(link);
    let m = crate::suite::module_for(path);
    let name = path.file_name().map_or_else(|| link.to_string(), |n| n.to_string_lossy().to_string());
    (
        match m {
            Some(m) => format!("{}  ·  {name}", m.title),
            None => name,
        },
        if path.exists() { link.to_string() } else { format!("{link}\n(not found)") },
        m,
    )
}
fn calendar_days(start: &str, due: &str) -> Vec<String> {
    match (crate::util::time::is_date(start).then(|| days(start)).flatten(), crate::util::time::is_date(due).then(|| days(due)).flatten()) {
        (Some(a), Some(z)) if a <= z => (a.max(z - 61)..=z).map(ymd).collect(),
        (_, Some(_)) => vec![due.to_string()],
        (Some(_), None) => vec![start.to_string()],
        _ => vec![],
    }
}
fn today_s() -> String {
    let (y, m, d) = crate::util::time::today();
    format!("{y:04}-{m:02}-{d:02}")
}
use crate::util::time::{days, ymd};
fn shift(s: &str, n: i64) -> String {
    ymd(days(s).unwrap_or(0) + n)
}
fn short_date(s: &str, today: &str) -> String {
    if !crate::util::time::is_date(s) {
        return s.to_string();
    }
    let m = s[5..7].parse::<usize>().unwrap_or(1).clamp(1, 12);
    let d = s[8..10].trim_start_matches('0');
    if s[0..4] == today[0..4] { format!("{} {d}", MONTHS[m - 1]) } else { format!("{} {d} {}", MONTHS[m - 1], &s[0..4]) }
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

fn paint_kind(p: &egui::Painter, r: Rect, kind: u8) {
    let k = (kind as usize).min(KINDS.len() - 1);
    let col = KINDS[k].1;
    p.rect_filled(r.shrink(0.5), 3.5, col);
    let c = r.center();
    let w = Stroke::new(1.5, crate::theme::TEXT);
    let pt = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    match k {
        0 => {
            p.add(egui::Shape::line(vec![pt(-3.4, 0.2), pt(-1.0, 2.6), pt(3.5, -2.5)], w));
        }
        1 => {
            p.circle_filled(c, 3.3, crate::theme::TEXT);
            p.circle_filled(c, 1.4, col);
        }
        2 => {
            p.add(egui::Shape::closed_line(
                vec![pt(-2.8, -3.8), pt(2.8, -3.8), pt(2.8, 3.8), pt(0.0, 1.5), pt(-2.8, 3.8)],
                Stroke::new(1.4, crate::theme::TEXT),
            ));
        }
        3 => {
            p.add(egui::Shape::closed_line(
                vec![pt(1.2, -4.4), pt(-2.8, 0.8), pt(0.2, 0.8), pt(-1.0, 4.4), pt(3.0, -0.9), pt(0.0, -0.9)],
                Stroke::new(1.2, crate::theme::TEXT),
            ));
        }
        4 => {
            p.circle_stroke(pt(0.0, -0.9), 2.7, w);
            p.line_segment([pt(-1.4, 3.4), pt(1.4, 3.4)], w);
        }
        _ => {
            for y in [-2.8f32, 0.0, 2.8] {
                p.line_segment([pt(-3.2, y), pt(3.2, y)], Stroke::new(1.3, crate::theme::TEXT));
            }
        }
    }
}
fn kind_badge(ui: &mut egui::Ui, c: &Card) -> egui::Response {
    if !c.icon.is_empty() {
        return ui
            .label(egui::RichText::new(&c.icon).size(crate::theme::text::BODY))
            .on_hover_text(KINDS[(c.kind as usize).min(KINDS.len() - 1)].0);
    }
    let (r, resp) = ui.allocate_exact_size(vec2(15.0, 15.0), egui::Sense::hover());
    paint_kind(ui.painter(), r, c.kind);
    resp.on_hover_text(KINDS[(c.kind as usize).min(KINDS.len() - 1)].0)
}
fn paint_prio(p: &egui::Painter, r: Rect, prio: u8) {
    let c = r.center();
    match prio {
        0 => {
            for x in [-4.0f32, 0.0, 4.0] {
                p.circle_filled(pos2(c.x + x, c.y + 2.5), 1.0, theme::TEXT_MUTED);
            }
        }
        4 => {
            p.rect_filled(Rect::from_center_size(c, vec2(12.0, 12.0)), 3.0, theme::DANGER);
            p.line_segment([pos2(c.x, c.y - 3.5), pos2(c.x, c.y + 1.0)], Stroke::new(1.8, crate::theme::TEXT));
            p.circle_filled(pos2(c.x, c.y + 3.3), 1.0, crate::theme::TEXT);
        }
        n => {
            let on = match n {
                1 => theme::TEXT_SECONDARY,
                2 => theme::DECORATION,
                _ => theme::ACCENT,
            };
            for k in 0..3u8 {
                let h = 4.0 + k as f32 * 3.0;
                let x = c.x - 4.5 + k as f32 * 4.0;
                p.rect_filled(
                    Rect::from_min_max(pos2(x, c.y + 5.0 - h), pos2(x + 2.6, c.y + 5.0)),
                    1.0,
                    if k < n { on } else { theme::CONTROL },
                );
            }
        }
    }
}
fn prio_icon(ui: &mut egui::Ui, prio: u8) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
    paint_prio(ui.painter(), r, prio);
    resp.on_hover_text(format!("Priority: {}", PRIORITY[(prio as usize).min(4)]))
}
fn avatar(ui: &mut egui::Ui, name: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
    let h = name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let ini: String = name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase();
    let colour = crate::team::load().who(name).map_or(PALETTE[h as usize % PALETTE.len()], |m| m.colour);
    ui.painter().circle_filled(r.center(), 9.0, rgb(colour).gamma_multiply(0.85));
    ui.painter().text(
        r.center(),
        egui::Align2::CENTER_CENTER,
        ini,
        egui::FontId::new(crate::theme::text::SMALL, theme::semibold()),
        crate::theme::TEXT,
    );
    resp.on_hover_text(name)
}
fn swatches(ui: &mut egui::Ui, cur: &mut [u8; 3]) -> bool {
    let mut changed = false;
    for c in PALETTE {
        let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(16.0, 16.0), egui::Sense::click(), "Pick any colour");
        ui.painter().rect_filled(r, 4.0, rgb(c));
        if *cur == c {
            ui.painter().rect_stroke(r.expand(1.5), 5.0, Stroke::new(1.5, theme::TEXT), egui::StrokeKind::Outside);
        }
        if resp.clicked() {
            *cur = c;
            changed = true;
        }
    }
    changed |= crate::theme::kit::color_edit_button_srgb(ui, cur).on_hover_text("Pick any colour").changed();
    changed
}
fn icon_grid(ui: &mut egui::Ui, cur: &mut String, allow_none: bool) -> bool {
    let mut changed = false;
    ui.set_max_width(260.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        if allow_none && ui.add(crate::theme::kit::Button::new(egui::RichText::new("None").small()).selected(cur.is_empty())).clicked() {
            cur.clear();
            changed = true;
        }
        for i in ICONS {
            if ui
                .add_sized(
                    [26.0, 26.0],
                    crate::theme::kit::Button::new(egui::RichText::new(*i).size(crate::theme::text::ICON))
                        .wrap_mode(egui::TextWrapMode::Extend)
                        .selected(cur == i)
                        .min_size(vec2(26.0, crate::theme::size::CONTROL)),
                )
                .clicked()
            {
                *cur = i.to_string();
                changed = true;
            }
        }
    });
    if changed {
        ui.close();
    }
    changed
}
fn date_edit(ui: &mut egui::Ui, s: &mut String, id: &str, today: &str) {
    let ok = s.is_empty() || crate::util::time::is_date(s);
    ui.add(crate::theme::kit::TextEdit::singleline(s).hint_text("YYYY-MM-DD").desired_width(112.0).text_color(if ok {
        theme::TEXT
    } else {
        theme::ACCENT
    }));
    ui.push_id(id, |ui| {
        crate::theme::icon_menu(ui, "down", "", |ui| {
            for (t, n) in [("Today", 0), ("Tomorrow", 1), ("In a week", 7), ("In two weeks", 14), ("In a month", 30)] {
                if crate::theme::btn_any(ui, t).clicked() {
                    *s = shift(today, n);
                    ui.close();
                }
            }
            ui.separator();
            if crate::theme::btn(ui, "Clear").clicked() {
                s.clear();
                ui.close();
            }
        })
    });
}

fn card_ui(
    ui: &mut egui::Ui,
    s: &Show,
    imgs: &HashMap<u32, Img>,
    bd: &Bd,
    c: &Card,
    done: bool,
    picked: bool,
    blocked: bool,
    kids: (usize, usize),
    today: &str,
    id: egui::Id,
) -> egui::Response {
    let out = egui::Frame::new()
        .fill(if picked { theme::SELECTED } else { theme::DOCK })
        .corner_radius(6.0)
        .stroke(if picked { Stroke::new(1.0, theme::ACCENT_FILL) } else { Stroke::new(1.0, theme::CONTROL) })
        .inner_margin(egui::Margin { left: 9, right: 9, top: if c.cover.is_some() { 10 } else { 7 }, bottom: 7 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(5.0, 4.0);
            ui.horizontal(|ui| {
                kind_badge(ui, c);
                if s.key {
                    ui.label(egui::RichText::new(key(bd, c.id)).small().color(theme::TEXT_MUTED));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    prio_icon(ui, c.priority);
                    if blocked {
                        ui.label(egui::RichText::new("⛔").small().color(theme::DANGER))
                            .on_hover_text(format!("Waits for {}", roadmap::waits_for(bd, c.id).unwrap_or_default()));
                    }
                });
            });
            if s.pics {
                if let Some(t) = c.images.first().and_then(|id| imgs.get(id)).and_then(|m| m.tex.as_ref()) {
                    let sz = t.size_vec2();
                    let w = ui.available_width();
                    let h = (w * sz.y / sz.x.max(1.0)).min(110.0);
                    ui.add(egui::Image::new(t).fit_to_exact_size(vec2(w, h)).maintain_aspect_ratio(true).corner_radius(4.0));
                }
            }
            let title = egui::RichText::new(if c.title.is_empty() { "Untitled" } else { &c.title }).color(if done {
                theme::TEXT_MUTED
            } else {
                theme::TEXT
            });
            ui.label(if done { title.strikethrough() } else { title });
            if blocked && let Some(waits) = roadmap::waits_for(bd, c.id) {
                ui.label(egui::RichText::new(format!("Waits for {waits}")).size(crate::theme::text::SMALL).color(theme::DANGER));
            }
            if !done && !c.blocks.is_empty() {
                ui.label(
                    egui::RichText::new(format!("Blocks {}", c.blocks.iter().map(|x| key(bd, *x)).collect::<Vec<_>>().join(", ")))
                        .size(crate::theme::text::SMALL)
                        .color(theme::TEXT_MUTED),
                );
            }
            if s.labels && !c.labels.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(4.0, 3.0);
                    for l in &c.labels {
                        if let Some((n, col)) = bd.labels.get(*l) {
                            egui::Frame::new()
                                .fill(rgb(*col).gamma_multiply(0.22))
                                .corner_radius(8.0)
                                .inner_margin(egui::Margin::symmetric(6, 0))
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new(n).size(crate::theme::text::SMALL).color(rgb(*col)));
                                });
                        }
                    }
                });
            }
            let done_checks = c.checks.iter().filter(|k| k.0).count();
            let mut bits: Vec<(String, Color32, &str)> = vec![];
            if s.dates && !c.due.is_empty() {
                let late = !done && crate::util::time::is_date(&c.due) && c.due.as_str() < today;
                let near = !done && !late && crate::util::time::is_date(&c.due) && c.due <= shift(today, 2);
                bits.push((
                    short_date(&c.due, today),
                    if late {
                        theme::ACCENT
                    } else if near {
                        theme::DECORATION
                    } else {
                        theme::TEXT_MUTED
                    },
                    if late { "Overdue" } else { "Due" },
                ));
            }
            if s.checks && !c.checks.is_empty() {
                bits.push((
                    format!("☑ {done_checks}/{}", c.checks.len()),
                    if done_checks == c.checks.len() { theme::SUCCESS } else { theme::TEXT_MUTED },
                    "Checklist",
                ));
            }
            if kids.0 > 0 {
                bits.push((
                    format!("↳ {}/{}", kids.1, kids.0),
                    if kids.1 == kids.0 { theme::SUCCESS } else { theme::TEXT_MUTED },
                    "Sub-tasks done",
                ));
            }
            if !c.comments.is_empty() {
                bits.push((format!("💬 {}", c.comments.len()), theme::TEXT_MUTED, "Comments"));
            }
            if !c.files.is_empty() {
                bits.push((format!("📎 {}", c.files.len()), theme::TEXT_MUTED, "Linked files"));
            }
            if s.pics && c.images.len() > 1 {
                bits.push((format!("🖼 {}", c.images.len()), theme::TEXT_MUTED, "Pictures"));
            }
            if s.points && c.points > 0 {
                bits.push((format!("{} pt", c.points), theme::INFO, "Estimate"));
            }
            if !bits.is_empty() || s.who && !c.who.is_empty() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for (t, col, tip) in bits {
                        ui.label(egui::RichText::new(t).size(crate::theme::text::SMALL).color(col)).on_hover_text(tip);
                    }
                    if s.who && !c.who.is_empty() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            avatar(ui, &c.who);
                        });
                    }
                });
            }
        })
        .response;
    if let Some(col) = c.cover {
        let r = out.rect;
        ui.painter().rect_filled(
            Rect::from_min_size(r.min, vec2(r.width(), 4.0)),
            egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 },
            rgb(col),
        );
    }
    ui.interact(out.rect, id, egui::Sense::click_and_drag())
}
fn card_menu(ui: &mut egui::Ui, boards: &[Bd], b: usize, acts: &mut Vec<Act>) {
    let bd = &boards[b];
    if crate::theme::btn(ui, "Open").clicked() {
        acts.push(Act::Cmd("open"));
        ui.close();
    }
    crate::theme::kit::menu_button(ui, "Status", |ui| {
        for (k, col) in bd.columns.iter().enumerate() {
            if crate::theme::btn_any(ui, &col.name).clicked() {
                acts.push(Act::Move { b, ids: vec![], to: b, col: k, before: None, lane: None });
                ui.close();
            }
        }
    });
    crate::theme::kit::menu_button(ui, "Priority", |ui| {
        for k in (0..PRIORITY.len()).rev() {
            ui.horizontal(|ui| {
                prio_icon(ui, k as u8);
                if crate::theme::btn_any(ui, bd.prio_name(k as u8)).clicked() {
                    acts.push(Act::Each(Edit::Prio(k as u8)));
                    ui.close();
                }
            });
        }
    });
    crate::theme::kit::menu_button(ui, "Type", |ui| {
        for k in 0..KINDS.len() {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(15.0, 15.0), egui::Sense::hover());
                paint_kind(ui.painter(), r, k as u8);
                if crate::theme::btn_any(ui, bd.kind_name(k as u8)).clicked() {
                    acts.push(Act::Each(Edit::Kind(k as u8)));
                    ui.close();
                }
            });
        }
    });
    if !bd.labels.is_empty() {
        crate::theme::kit::menu_button(ui, "Label", |ui| {
            for (k, (n, c)) in bd.labels.iter().enumerate() {
                if crate::theme::btn_any(ui, egui::RichText::new(n).color(rgb(*c))).clicked() {
                    acts.push(Act::Each(Edit::Label(k, true)));
                    ui.close();
                }
            }
        });
    }
    if boards.len() > 1 {
        crate::theme::kit::menu_button(ui, "Move to board", |ui| {
            for (k, o) in boards.iter().enumerate() {
                if k != b && crate::theme::btn_any(ui, format!("{} {}", o.icon, o.name)).clicked() {
                    acts.push(Act::Move { b, ids: vec![], to: k, col: 0, before: None, lane: None });
                    ui.close();
                }
            }
        });
    }
    ui.separator();
    if crate::theme::btn(ui, "Duplicate          Ctrl+D").clicked() {
        acts.push(Act::Cmd("dup"));
        ui.close();
    }
    if crate::theme::btn(ui, "Copy key").clicked() {
        acts.push(Act::Cmd("copykey"));
        ui.close();
    }
    if crate::theme::btn(ui, "Archive").clicked() {
        acts.push(Act::Each(Edit::Archive(true)));
        ui.close();
    }
    if crate::theme::btn_any(ui, egui::RichText::new("Delete               Del").color(theme::DANGER)).clicked() {
        acts.push(Act::Cmd("delete"));
        ui.close();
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
            show: Show { key: true, labels: true, dates: true, who: true, points: true, checks: true, pics: true },
            sort: (0, false),
            month: (y, m),
            folded_lanes: HashSet::new(),
            new_check: String::new(),
            new_label: String::new(),
            new_sub: String::new(),
            new_comment: String::new(),
            quick_add: None,
            edit_md: false,
            bulk_who: String::new(),
            bulk_due: String::new(),
            roadmap: Default::default(),
            imgs: HashMap::new(),
            pic: None,
            settings: None,
            confirm_del: None,
            deleted: None,
            todo: vec![],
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
    fn delete_with_undo(&mut self, b: usize, ids: &[u32]) {
        let Some(before) = self.doc.boards.get(b).cloned() else { return };
        let gone: Vec<&Card> = ids.iter().filter_map(|id| card(&before, *id)).collect();
        let what = match gone.as_slice() {
            [] => return,
            [c] => format!("Deleted “{}”", c.title),
            many => format!("Deleted {} cards", many.len()),
        };
        let imgs = self.delete_cards(b, ids);
        let after = self.doc.boards[b].clone();
        self.deleted = Some(Deleted { b, before, after, imgs, what });
    }
    fn undo_delete(&mut self) {
        let Some(d) = self.deleted.take() else { return };
        if self.doc.boards.get(d.b) == Some(&d.after) {
            self.doc.boards[d.b] = d.before;
            self.imgs.extend(d.imgs);
        }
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
    fn delete_cards(&mut self, b: usize, ids: &[u32]) -> Vec<(u32, Img)> {
        let mut imgs = vec![];
        let Some(bd) = self.doc.boards.get_mut(b) else { return imgs };
        for col in &mut bd.columns {
            col.cards.retain(|c| {
                let gone = ids.contains(&c.id);
                gone.then(|| {
                    for i in &c.images {
                        imgs.extend(self.imgs.remove(i).map(|m| (*i, m)));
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
        imgs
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
            bd.icon = ICONS[(n * 7) % ICONS.len()].to_string();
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
        bd.icon = ICONS[(n * 7) % ICONS.len()].to_string();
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
                let id = self.new_card(b, col, "New card", 0, None);
                self.fit_filter(b, id);
                self.pb = b;
                self.picked = vec![id];
            }
            "board" => self.new_board(None),
            "dupboard" => self.new_board(Some(b)),
            "settings" => self.settings = Some(b),
            "delete" => {
                let ids = self.picked_ids();
                self.delete_with_undo(self.pb, &ids);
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

    fn board_view(&mut self, ui: &mut egui::Ui, b: usize, pane: usize, f: &Flt, acts: &mut Vec<Act>, zones: &mut Vec<Zone>) {
        let (w, fw) = (264.0f32, 42.0f32);
        let g = self.group;
        let full_h = ui.available_height();
        let bd = &self.doc.boards[b];
        let bl = blocked_set(bd);
        let kids: HashMap<u32, (usize, usize)> = {
            let mut m: HashMap<u32, (usize, usize)> = HashMap::new();
            for col in &bd.columns {
                for c in col.cards.iter().filter(|c| c.parent > 0 && !c.archived) {
                    let e = m.entry(c.parent).or_default();
                    e.0 += 1;
                    if col.state >= 3 {
                        e.1 += 1;
                    }
                }
            }
            m
        };
        let mut lanes: Vec<String> = if g == 0 {
            vec![String::new()]
        } else {
            let mut v: Vec<String> = bd
                .columns
                .iter()
                .flat_map(|col| col.cards.iter().filter(|c| shows(f, bd, col, c, &bl)).map(|c| lane_val(c, g)))
                .collect::<HashSet<_>>()
                .into_iter()
                .collect();
            v.sort_by_key(|x| lane_sort(g, x));
            if v.is_empty() {
                v.push(lane_val(&Card::default(), g));
            }
            v
        };
        if g == 4 {
            lanes.retain(|v| v == "0" || bd.columns.iter().any(|c| c.cards.iter().any(|x| x.id.to_string() == *v)));
        }
        let mut order = vec![];
        egui::ScrollArea::both().id_salt(("board_scroll", pane, b)).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 8.0);
            ui.horizontal_top(|ui| {
                let n = self.doc.boards[b].columns.len();
                for ci in 0..n {
                    let col = &mut self.doc.boards[b].columns[ci];
                    let folded = col.folded;
                    let (count, pts) = col.cards.iter().filter(|c| !c.archived).fold((0u32, 0u32), |a, c| (a.0 + 1, a.1 + c.points));
                    let over = col.wip > 0 && count > col.wip;
                    let r = egui::Frame::new()
                        .fill(theme::FIELD)
                        .corner_radius(8.0)
                        .inner_margin(egui::Margin { left: 8, right: 6, top: 9, bottom: 6 })
                        .show(ui, |ui| {
                            ui.set_width(if folded { fw - 14.0 } else { w - 14.0 });
                            if folded {
                                ui.vertical_centered(|ui| {
                                    if crate::theme::icon_btn(ui, "right", "").on_hover_text("Unfold").clicked() {
                                        acts.push(Act::ColOp(b, ci, ColOp::Fold));
                                    }
                                    ui.label(egui::RichText::new(count.to_string()).color(if over {
                                        theme::DANGER
                                    } else {
                                        theme::TEXT_MUTED
                                    }));
                                });
                                return;
                            }
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                ui.add(
                                    crate::theme::kit::TextEdit::singleline(&mut col.name)
                                        .desired_width(w - 120.0)
                                        .frame(egui::Frame::NONE)
                                        .font(egui::FontId::new(crate::theme::text::BODY, theme::semibold())),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    crate::theme::kit::menu_button(ui, "•••", |ui| {
                                        ui.label(egui::RichText::new("State").small().color(theme::TEXT_MUTED));
                                        ui.horizontal_wrapped(|ui| {
                                            for (k, s) in STATES.iter().enumerate() {
                                                crate::theme::kit::selectable_value(ui, &mut col.state, k as u8, *s);
                                            }
                                        });
                                        ui.label(egui::RichText::new("Colour").small().color(theme::TEXT_MUTED));
                                        ui.horizontal_wrapped(|ui| {
                                            swatches(ui, &mut col.color);
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label("WIP limit");
                                            ui.add(crate::theme::kit::DragValue::new(&mut col.wip).range(0..=99))
                                                .on_hover_text("Most cards this column should hold; 0 = no limit");
                                        });
                                        ui.separator();
                                        if crate::theme::btn(ui, "Sort by priority").clicked() {
                                            acts.push(Act::ColOp(b, ci, ColOp::SortPrio));
                                            ui.close();
                                        }
                                        if crate::theme::btn(ui, "Sort by due date").clicked() {
                                            acts.push(Act::ColOp(b, ci, ColOp::SortDue));
                                            ui.close();
                                        }
                                        if crate::theme::btn(ui, "Fold").clicked() {
                                            acts.push(Act::ColOp(b, ci, ColOp::Fold));
                                            ui.close();
                                        }
                                        if crate::theme::btn(ui, "Move left").clicked() {
                                            acts.push(Act::ColOp(b, ci, ColOp::Left));
                                            ui.close();
                                        }
                                        if crate::theme::btn(ui, "Move right").clicked() {
                                            acts.push(Act::ColOp(b, ci, ColOp::Right));
                                            ui.close();
                                        }
                                        if n > 1
                                            && crate::theme::btn_any(
                                                ui,
                                                egui::RichText::new(if count > 0 {
                                                    "Delete (cards go to the next column)"
                                                } else {
                                                    "Delete column"
                                                })
                                                .color(theme::DANGER),
                                            )
                                            .clicked()
                                        {
                                            acts.push(Act::ColOp(b, ci, ColOp::Delete));
                                            ui.close();
                                        }
                                    });
                                    let wip = if col.wip > 0 { format!("{count}/{}", col.wip) } else { count.to_string() };
                                    ui.label(egui::RichText::new(wip).color(if over { theme::DANGER } else { theme::TEXT_MUTED }))
                                        .on_hover_text(if over { "Over the WIP limit" } else { "Cards" });
                                    if pts > 0 {
                                        ui.label(egui::RichText::new(format!("{pts} pt")).small().color(theme::INFO));
                                    }
                                    if col.state >= 3 {
                                        ui.label(egui::RichText::new("✔").color(theme::SUCCESS))
                                            .on_hover_text(format!("{} column: its cards count as finished", STATES[col.state as usize]));
                                    }
                                });
                            });
                        })
                        .response
                        .rect;
                    let col = &self.doc.boards[b].columns[ci];
                    ui.painter().rect_filled(
                        Rect::from_min_size(r.min + vec2(6.0, 2.0), vec2(r.width() - 12.0, 3.0)),
                        1.5,
                        if over { theme::DANGER } else { rgb(col.color) },
                    );
                }
                let add = ui
                    .add_sized(
                        [32.0, 32.0],
                        crate::theme::kit::Button::new("+").wrap_mode(egui::TextWrapMode::Extend).min_size(vec2(32.0, 32.0)),
                    )
                    .on_hover_text("Add a column");
                add.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "+ Column"));
                if add.clicked() {
                    acts.push(Act::Cmd("column"));
                }
            });
            let bd = &self.doc.boards[b];
            for lv in &lanes {
                if g != 0 {
                    let lk = format!("{b}:{g}:{lv}");
                    let folded = self.folded_lanes.contains(&lk);
                    let n: usize = bd
                        .columns
                        .iter()
                        .map(|col| col.cards.iter().filter(|c| shows(f, bd, col, c, &bl) && lane_val(c, g) == *lv).count())
                        .sum();
                    let hr = ui
                        .horizontal(|ui| {
                            if g == 1 && !lv.is_empty() {
                                avatar(ui, lv);
                            }
                            if g == 2 {
                                prio_icon(ui, lv.parse().unwrap_or(0));
                            }
                            if g == 3 {
                                let (r, _) = ui.allocate_exact_size(vec2(15.0, 15.0), egui::Sense::hover());
                                paint_kind(ui.painter(), r, lv.parse().unwrap_or(0));
                            }
                            ui.add(
                                crate::theme::kit::Button::new(
                                    egui::RichText::new(format!("{} {}", if folded { "▸" } else { "▾" }, lane_name(bd, g, lv)))
                                        .font(egui::FontId::new(crate::theme::text::BODY, theme::semibold()))
                                        .color(theme::TEXT_SECONDARY),
                                )
                                .frame(false),
                            )
                            .clicked()
                        })
                        .inner;
                    ui.label(egui::RichText::new(format!("{n}")).small().color(theme::TEXT_MUTED));
                    if hr {
                        if folded {
                            self.folded_lanes.remove(&lk);
                        } else {
                            self.folded_lanes.insert(lk);
                        }
                    }
                    if folded {
                        continue;
                    }
                }
                ui.horizontal_top(|ui| {
                    for (ci, col) in bd.columns.iter().enumerate() {
                        let mut ys = vec![];
                        let out = egui::Frame::new()
                            .fill(if col.state >= 3 { theme::FIELD.gamma_multiply(0.9) } else { theme::FIELD })
                            .corner_radius(8.0)
                            .inner_margin(egui::Margin::same(7))
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(if col.folded { fw - 14.0 } else { w - 14.0 });
                                    if g == 0 {
                                        ui.set_min_height((full_h - 70.0).max(160.0));
                                    } else {
                                        ui.set_min_height(54.0);
                                    }
                                    if col.folded {
                                        let (r, _) = ui.allocate_exact_size(vec2(fw - 14.0, 120.0), egui::Sense::hover());
                                        let gal = ui.painter().layout_no_wrap(
                                            col.name.clone(),
                                            egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
                                            theme::TEXT_SECONDARY,
                                        );
                                        ui.painter().add(
                                            egui::epaint::TextShape::new(
                                                pos2(r.center().x + 7.0, r.min.y + 4.0),
                                                gal,
                                                theme::TEXT_SECONDARY,
                                            )
                                            .with_angle(std::f32::consts::FRAC_PI_2),
                                        );
                                        return;
                                    }
                                    if let Some(note) = hidden_note(f, bd, col, (g != 0).then_some((g, lv.as_str())), &bl) {
                                        ui.label(egui::RichText::new(note).small().color(theme::TEXT_MUTED));
                                    }
                                    let mut cards = |ui: &mut egui::Ui| {
                                        for c in col.cards.iter().filter(|c| shows(f, bd, col, c, &bl) && (g == 0 || lane_val(c, g) == *lv))
                                        {
                                            let picked = self.pb == b && self.picked.contains(&c.id);
                                            let hid = egui::Id::unique(("bcard_h", pane, b, c.id));
                                            if let Some(h) = ui.data(|d| d.get_temp::<f32>(hid)) {
                                                let guess = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), h));
                                                if !ui.clip_rect().expand(240.0).intersects(guess) {
                                                    let (r, _) = ui.allocate_exact_size(guess.size(), egui::Sense::hover());
                                                    ys.push((r.center().y, c.id));
                                                    order.push(c.id);
                                                    continue;
                                                }
                                            }
                                            let r = card_ui(
                                                ui,
                                                &self.show,
                                                &self.imgs,
                                                bd,
                                                c,
                                                col.state >= 3,
                                                picked,
                                                bl.contains(&c.id),
                                                kids.get(&c.id).copied().unwrap_or_default(),
                                                &f.today,
                                                egui::Id::unique(("bcard", pane, b, c.id)),
                                            );
                                            ui.data_mut(|d| d.insert_temp(hid, r.rect.height()));
                                            ys.push((r.rect.center().y, c.id));
                                            order.push(c.id);
                                            if r.clicked() {
                                                acts.push(Act::Pick(b, c.id, ui.input(|i| i.modifiers), vec![]));
                                            }
                                            if r.drag_started() {
                                                acts.push(Act::Drag(b, c.id));
                                            }
                                            if r.secondary_clicked() {
                                                acts.push(Act::PickIfNot(b, c.id));
                                            }
                                            r.context_menu(|ui| card_menu(ui, &self.doc.boards, b, acts));
                                        }
                                    };
                                    if g == 0 {
                                        egui::ScrollArea::vertical()
                                            .id_salt(("board_col", pane, b, ci))
                                            .max_height((full_h - 108.0).max(140.0))
                                            .min_scrolled_height(140.0)
                                            .auto_shrink([false, true])
                                            .show(ui, |ui| cards(ui));
                                    } else {
                                        cards(ui);
                                    }
                                    let lane = (g != 0).then(|| lv.clone());
                                    match &mut self.quick_add {
                                        Some((qb, qc, ql, text)) if *qb == b && *qc == ci && *ql == lane => {
                                            let qid = egui::Id::unique(("bquick", pane, b, ci, lane.clone()));
                                            let fresh = !ui.memory(|m| m.has_focus(qid))
                                                && !ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
                                            if fresh {
                                                ui.memory_mut(|m| m.request_focus(qid));
                                            }
                                            let ctrl_enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
                                            let e = ui.add(
                                                crate::theme::kit::TextEdit::multiline(text)
                                                    .id(qid)
                                                    .hint_text("Title, then Enter (Ctrl+Enter adds and keeps typing)")
                                                    .desired_rows(2)
                                                    .desired_width(f32::INFINITY),
                                            );
                                            let (enter, esc) = ui.input(|i| {
                                                (i.key_pressed(egui::Key::Enter) && !i.modifiers.shift, i.key_pressed(egui::Key::Escape))
                                            });
                                            let enter = enter || ctrl_enter;
                                            if enter {
                                                let t = text.trim().to_string();
                                                text.clear();
                                                if !t.is_empty() {
                                                    acts.push(Act::New { b, col: ci, title: t, parent: 0, lane: lane.clone() });
                                                }
                                            }
                                            if esc || e.lost_focus() && !enter {
                                                self.quick_add = None;
                                            }
                                        }
                                        _ => {
                                            if ui
                                                .add(
                                                    crate::theme::kit::Button::new(
                                                        egui::RichText::new("+ Add card").color(theme::TEXT_MUTED),
                                                    )
                                                    .frame(false),
                                                )
                                                .clicked()
                                            {
                                                self.quick_add = Some((b, ci, lane, String::new()));
                                            }
                                        }
                                    }
                                });
                            });
                        zones.push(Zone {
                            b,
                            col: ci,
                            lane: (g != 0).then(|| lv.clone()),
                            day: None,
                            rect: out.response.rect.intersect(ui.clip_rect()),
                            cards: ys,
                        });
                    }
                });
            }
        });
        for a in acts.iter_mut() {
            if let Act::Pick(_, _, _, o) = a {
                if o.is_empty() {
                    *o = order.clone();
                }
            }
        }
    }
    fn list_view(&mut self, ui: &mut egui::Ui, b: usize, pane: usize, f: &Flt, acts: &mut Vec<Act>) {
        let bd = &self.doc.boards[b];
        let pn = bd.prio_names();
        let bl = &blocked_set(bd);
        let mut rows: Vec<(usize, &Card)> = bd
            .columns
            .iter()
            .enumerate()
            .flat_map(|(ci, col)| col.cards.iter().filter(move |c| shows(f, bd, col, c, bl)).map(move |c| (ci, c)))
            .collect();
        let skey = |(ci, c): &(usize, &Card), k: usize| -> String {
            match k {
                0 => format!("{:08}", c.id),
                1 => c.kind.to_string(),
                2 => c.title.to_lowercase(),
                3 => format!("{ci:04}"),
                4 => (9 - c.priority).to_string(),
                5 => {
                    if c.who.is_empty() {
                        "~".into()
                    } else {
                        c.who.to_lowercase()
                    }
                }
                6 => format!("{:08}", c.points),
                7 => {
                    if c.start.is_empty() {
                        "9999".into()
                    } else {
                        c.start.clone()
                    }
                }
                _ => {
                    if c.due.is_empty() {
                        "9999".into()
                    } else {
                        c.due.clone()
                    }
                }
            }
        };
        rows.sort_by(|a, b2| {
            let o = skey(a, self.sort.0).cmp(&skey(b2, self.sort.0));
            if self.sort.1 { o.reverse() } else { o }
        });
        let order: Vec<u32> = rows.iter().map(|r| r.1.id).collect();
        let mut sort = self.sort;
        egui::ScrollArea::both().id_salt(("board_list", pane, b)).auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new(("board_list_grid", pane, b)).striped(true).min_col_width(40.0).spacing(vec2(16.0, 7.0)).show(ui, |ui| {
                for (k, h) in
                    ["Key", "Type", "Title", "Status", "Priority", "Owner", "Est.", "Start", "Due", "Labels", "Progress", "Waits for"]
                        .iter()
                        .enumerate()
                {
                    if k > 8 {
                        ui.label(egui::RichText::new(*h).color(theme::TEXT_SECONDARY));
                        continue;
                    }
                    if crate::theme::kit::selectable_label(
                        ui,
                        sort.0 == k,
                        egui::RichText::new(format!("{h}{}", if sort.0 == k { if sort.1 { " ↓" } else { " ↑" } } else { "" }))
                            .color(theme::TEXT_SECONDARY),
                    )
                    .clicked()
                    {
                        sort = (k, sort.0 == k && !sort.1);
                    }
                }
                ui.end_row();
                for (ci, c) in &rows {
                    let col = &bd.columns[*ci];
                    ui.label(egui::RichText::new(key(bd, c.id)).color(theme::TEXT_MUTED));
                    kind_badge(ui, c);
                    let r = crate::theme::kit::selectable_label(
                        ui,
                        self.pb == b && self.picked.contains(&c.id),
                        if col.state >= 3 {
                            egui::RichText::new(&c.title).strikethrough().color(theme::TEXT_MUTED)
                        } else {
                            egui::RichText::new(&c.title)
                        },
                    );
                    if r.clicked() {
                        acts.push(Act::Pick(b, c.id, ui.input(|i| i.modifiers), order.clone()));
                    }
                    if r.secondary_clicked() {
                        acts.push(Act::PickIfNot(b, c.id));
                    }
                    r.context_menu(|ui| card_menu(ui, &self.doc.boards, b, acts));
                    ui.horizontal(|ui| {
                        let (d, _) = ui.allocate_exact_size(vec2(8.0, 8.0), egui::Sense::hover());
                        ui.painter().circle_filled(d.center(), 4.0, rgb(col.color));
                        ui.label(&col.name);
                    });
                    ui.horizontal(|ui| {
                        prio_icon(ui, c.priority);
                        ui.label(pn[(c.priority as usize).min(4)].as_str());
                    });
                    ui.horizontal(|ui| {
                        if !c.who.is_empty() {
                            avatar(ui, &c.who);
                        }
                        ui.label(&c.who);
                    });
                    ui.label(if c.points > 0 { c.points.to_string() } else { String::new() });
                    ui.label(short_date(&c.start, &f.today));
                    ui.label(egui::RichText::new(short_date(&c.due, &f.today)).color(
                        if col.state < 3 && crate::util::time::is_date(&c.due) && c.due < f.today {
                            theme::ACCENT
                        } else {
                            theme::TEXT_SECONDARY
                        },
                    ));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for l in &c.labels {
                            if let Some((n, lc)) = bd.labels.get(*l) {
                                ui.label(egui::RichText::new(n).small().color(rgb(*lc)));
                            }
                        }
                    });
                    if c.checks.is_empty() {
                        ui.label("");
                    } else {
                        let d = c.checks.iter().filter(|k| k.0).count();
                        ui.add(egui::ProgressBar::new(d as f32 / c.checks.len() as f32).desired_width(70.0).desired_height(6.0));
                    }
                    ui.label(egui::RichText::new(roadmap::waits_for(bd, c.id).unwrap_or_default()).color(theme::DANGER));
                    ui.end_row();
                }
            });
        });
        self.sort = sort;
    }
    fn calendar_view(&mut self, ui: &mut egui::Ui, b: usize, pane: usize, f: &Flt, acts: &mut Vec<Act>, zones: &mut Vec<Zone>) {
        let (y, m) = self.month;
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, "‹").clicked() {
                self.month = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
            }
            ui.label(
                egui::RichText::new(format!("{} {y}", MONTHS[(m as usize).clamp(1, 12) - 1]))
                    .font(egui::FontId::new(crate::theme::text::HEADING, theme::semibold())),
            );
            if crate::theme::btn(ui, "›").clicked() {
                self.month = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
            }
            if crate::theme::btn(ui, "Today").clicked() {
                let (ty, tm, _) = crate::util::time::today();
                self.month = (ty, tm);
            }
        });
        let first = days(&format!("{y:04}-{m:02}-01")).unwrap_or(0);
        let start = first - (first + 3).rem_euclid(7);
        let bd = &self.doc.boards[b];
        let bl = blocked_set(bd);
        let mut by_day: HashMap<&str, Vec<(&Column, &Card)>> = HashMap::new();
        let spans: Vec<(String, usize, usize)> = bd
            .columns
            .iter()
            .enumerate()
            .flat_map(|(ci, col)| {
                col.cards
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| shows(f, bd, col, c, &bl))
                    .flat_map(move |(i, c)| calendar_days(&c.start, &c.due).into_iter().map(move |d| (d, ci, i)))
            })
            .collect();
        for (d, ci, i) in &spans {
            by_day.entry(d.as_str()).or_default().push((&bd.columns[*ci], &bd.columns[*ci].cards[*i]));
        }
        let cw = ((ui.available_width() - 6.0 * 4.0) / 7.0).floor().max(90.0);
        let ch = ((ui.available_height() - 30.0 - 5.0 * 4.0) / 6.0).floor().max(86.0);
        let mut order = vec![];
        egui::ScrollArea::both().id_salt(("board_cal", pane, b)).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            ui.horizontal(|ui| {
                for d in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] {
                    ui.add_sized(vec2(cw, 16.0), egui::Label::new(egui::RichText::new(d).small().color(theme::TEXT_MUTED)));
                }
            });
            for wk in 0..6 {
                ui.horizontal(|ui| {
                    for d in 0..7 {
                        let n = start + wk * 7 + d;
                        let date = ymd(n);
                        let inside = date[5..7].parse::<u32>().ok() == Some(m);
                        let (r, _) = ui.allocate_exact_size(vec2(cw, ch), egui::Sense::hover());
                        let p = ui.painter();
                        p.rect_filled(r, 6.0, if inside { theme::FIELD } else { theme::BACKGROUND });
                        if date == f.today {
                            p.rect_stroke(r, 6.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
                        }
                        p.text(
                            r.min + vec2(7.0, 5.0),
                            egui::Align2::LEFT_TOP,
                            date[8..10].trim_start_matches('0'),
                            egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
                            if inside { theme::TEXT_SECONDARY } else { theme::TEXT_MUTED },
                        );
                        let list = by_day.get(date.as_str()).cloned().unwrap_or_default();
                        let fit = ((ch - 26.0) / 19.0).floor().max(1.0) as usize;
                        for (k, (col, c)) in list.iter().enumerate().take(fit) {
                            let rr = Rect::from_min_size(pos2(r.min.x + 4.0, r.min.y + 23.0 + k as f32 * 19.0), vec2(cw - 8.0, 17.0));
                            if k + 1 == fit && list.len() > fit {
                                ui.painter().text(
                                    rr.left_center() + vec2(4.0, 0.0),
                                    egui::Align2::LEFT_CENTER,
                                    format!("+{} more", list.len() - k),
                                    egui::FontId::proportional(crate::theme::text::SMALL),
                                    theme::TEXT_MUTED,
                                );
                                break;
                            }
                            let resp =
                                ui.interact(rr, egui::Id::unique(("bcal", pane, b, c.id, wk * 7 + d)), egui::Sense::click_and_drag());
                            let picked = self.pb == b && self.picked.contains(&c.id);
                            let p = ui.painter();
                            p.rect_filled(
                                rr,
                                4.0,
                                if picked {
                                    theme::SELECTED
                                } else if resp.hovered() {
                                    theme::CONTROL
                                } else {
                                    theme::DOCK
                                },
                            );
                            p.rect_filled(Rect::from_min_size(rr.min, vec2(3.0, rr.height())), 1.5, rgb(col.color));
                            paint_kind(p, Rect::from_center_size(rr.left_center() + vec2(12.0, 0.0), vec2(12.0, 12.0)), c.kind);
                            let starts = c.start == date && c.start != c.due;
                            let named = if starts { format!("Starts: {}", c.title) } else { c.title.clone() };
                            let maxc = ((cw - 34.0) / 6.3) as usize;
                            let t: String = if named.chars().count() > maxc {
                                named.chars().take(maxc.saturating_sub(1)).collect::<String>() + "…"
                            } else {
                                named
                            };
                            p.text(
                                rr.left_center() + vec2(22.0, 0.0),
                                egui::Align2::LEFT_CENTER,
                                t,
                                egui::FontId::proportional(crate::theme::text::BODY),
                                if col.state >= 3 { theme::TEXT_MUTED } else { theme::TEXT },
                            );
                            order.push(c.id);
                            let resp = resp.on_hover_text(format!("{}  {}\n{}", key(bd, c.id), c.title, col.name));
                            if resp.clicked() {
                                acts.push(Act::Pick(b, c.id, ui.input(|i| i.modifiers), vec![]));
                            }
                            if resp.drag_started() {
                                acts.push(Act::Drag(b, c.id));
                            }
                            if resp.secondary_clicked() {
                                acts.push(Act::PickIfNot(b, c.id));
                            }
                            resp.context_menu(|ui| card_menu(ui, &self.doc.boards, b, acts));
                        }
                        zones.push(Zone { b, col: 0, lane: None, day: Some(date), rect: r.intersect(ui.clip_rect()), cards: vec![] });
                    }
                });
            }
        });
        for a in acts.iter_mut() {
            if let Act::Pick(_, _, _, o) = a {
                if o.is_empty() {
                    *o = order.clone();
                }
            }
        }
    }
    fn archive_view(&mut self, ui: &mut egui::Ui, b: usize, pane: usize, f: &Flt, acts: &mut Vec<Act>) {
        let bd = &self.doc.boards[b];
        let (rows, hidden) = archived_rows(f, bd);
        if rows.is_empty() {
            ui.add_space(30.0);
            let why = if hidden > 0 {
                "No archived card matches the search and filters."
            } else {
                "No archived cards. Right-click a card to archive it."
            };
            ui.vertical_centered(|ui| ui.label(egui::RichText::new(why).color(theme::TEXT_MUTED)));
            return;
        }
        egui::ScrollArea::vertical().id_salt(("board_arch", pane, b)).auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new(("board_arch_grid", pane, b)).striped(true).spacing(vec2(16.0, 7.0)).show(ui, |ui| {
                for (col, c) in rows {
                    ui.label(egui::RichText::new(key(bd, c.id)).color(theme::TEXT_MUTED));
                    kind_badge(ui, c);
                    ui.label(&c.title);
                    ui.label(egui::RichText::new(&col.name).color(theme::TEXT_SECONDARY));
                    if crate::theme::btn(ui, "Restore").clicked() {
                        acts.push(Act::PickIfNot(b, c.id));
                        acts.push(Act::Each(Edit::Archive(false)));
                    }
                    if crate::theme::btn_any(ui, egui::RichText::new("Delete").color(theme::DANGER)).clicked() {
                        acts.push(Act::PickIfNot(b, c.id));
                        acts.push(Act::Cmd("delete"));
                    }
                    ui.end_row();
                }
            });
        });
    }

    fn card_panel(&mut self, ui: &mut egui::Ui, b: usize, id: u32, today: &str, acts: &mut Vec<Act>) {
        let Some((ci, i)) = find(&self.doc.boards[b], id) else { return };
        let bd = &self.doc.boards[b];
        let (kn, pn) = (bd.kind_names(), bd.prio_names());
        let k = key(bd, id);
        let col_names: Vec<String> = bd.columns.iter().map(|c| c.name.clone()).collect();
        let labels = bd.labels.clone();
        let others: Vec<(u32, String, u8)> = bd
            .columns
            .iter()
            .flat_map(|c| c.cards.iter())
            .filter(|c| c.id != id && !c.archived)
            .map(|c| (c.id, format!("{}  {}", key(bd, c.id), c.title), c.kind))
            .collect();
        let children: Vec<(u32, String, bool, u8)> = bd
            .columns
            .iter()
            .flat_map(|col| col.cards.iter().filter(|c| c.parent == id).map(move |c| (c.id, c.title.clone(), col.state >= 3, c.kind)))
            .collect();
        let blocked_by: Vec<(u32, String)> = bd
            .columns
            .iter()
            .flat_map(|c| c.cards.iter())
            .filter(|c| c.blocks.contains(&id))
            .map(|c| (c.id, format!("{}  {}", key(bd, c.id), c.title)))
            .collect();
        let mut owners: Vec<String> = bd
            .columns
            .iter()
            .flat_map(|c| c.cards.iter())
            .map(|c| c.who.trim().to_string())
            .filter(|w| !w.is_empty())
            .chain(crate::team::load().names())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        owners.sort();
        let name_of = |x: u32| others.iter().find(|o| o.0 == x).map_or_else(|| format!("#{x}"), |o| o.1.clone());
        let mut add_label = false;

        crate::ui::dock::movable::movable(
            ui,
            "board_card",
            crate::ui::dock::Edge::Right,
            crate::theme::size::DOCK_CARD,
            &dock_spec("board_card", CARD_TAB),
            Default::default(),
            |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let c = &mut self.doc.boards[b].columns[ci].cards[i];
                    let soft = |t: &str| egui::RichText::new(t).color(theme::TEXT_SECONDARY);
                    let head = |t: &str| {
                        egui::RichText::new(t)
                            .font(egui::FontId::new(crate::theme::text::SMALL, theme::semibold()))
                            .color(theme::TEXT_MUTED)
                    };
                    ui.horizontal(|ui| {
                        kind_badge(ui, c);
                        crate::theme::kit::menu_button(ui, kn[(c.kind as usize).min(KINDS.len() - 1)].as_str(), |ui| {
                            for (n, t) in kn.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    let (r, _) = ui.allocate_exact_size(vec2(15.0, 15.0), egui::Sense::hover());
                                    paint_kind(ui.painter(), r, n as u8);
                                    if crate::theme::btn_any(ui, t.as_str()).clicked() {
                                        c.kind = n as u8;
                                        ui.close();
                                    }
                                });
                            }
                        });
                        ui.label(egui::RichText::new(&k).color(theme::TEXT_MUTED));
                        if crate::theme::small(ui, "Copy").on_hover_text("Copy key and title").clicked() {
                            ui.ctx().copy_text(format!("{k} {}", c.title));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::theme::icon_btn(ui, "close", "").on_hover_text("Close (Esc)").clicked() {
                                acts.push(Act::Cmd("close"));
                            }
                            crate::theme::kit::menu_button(ui, if c.icon.is_empty() { "☺".to_string() } else { c.icon.clone() }, |ui| {
                                ui.label(
                                    egui::RichText::new("Card icon (shown instead of the type badge)").small().color(theme::TEXT_MUTED),
                                );
                                icon_grid(ui, &mut c.icon, true);
                            })
                            .response
                            .on_hover_text("Icon");
                        });
                    });
                    ui.add(
                        crate::theme::kit::TextEdit::multiline(&mut c.title)
                            .id(egui::Id::unique(("board_title", b, id)))
                            .hint_text("Card title")
                            .desired_rows(1)
                            .desired_width(f32::INFINITY)
                            .font(egui::FontId::new(crate::theme::text::HEADING, theme::semibold())),
                    );
                    ui.add_space(4.0);
                    egui::Grid::new("board_props").num_columns(2).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
                        ui.label(soft("Status"));
                        let mut to = ci;
                        crate::theme::kit::ComboBox::from_id_salt("board_status").selected_text(&col_names[ci]).width(170.0).show_ui(
                            ui,
                            |ui| {
                                for (n, name) in col_names.iter().enumerate() {
                                    crate::theme::kit::selectable_value(ui, &mut to, n, name);
                                }
                            },
                        );
                        if to != ci {
                            acts.push(Act::Move { b, ids: vec![id], to: b, col: to, before: None, lane: None });
                        }
                        ui.end_row();
                        ui.label(soft("Priority"));
                        ui.horizontal(|ui| {
                            prio_icon(ui, c.priority);
                            crate::theme::kit::ComboBox::from_id_salt("board_prio")
                                .selected_text(pn[(c.priority as usize).min(4)].as_str())
                                .width(150.0)
                                .show_ui(ui, |ui| {
                                    for (n, p) in pn.iter().enumerate().rev() {
                                        crate::theme::kit::selectable_value(ui, &mut c.priority, n as u8, p.as_str());
                                    }
                                });
                        });
                        ui.end_row();
                        ui.label(soft("Owner"));
                        ui.horizontal(|ui| {
                            if !c.who.is_empty() {
                                avatar(ui, &c.who);
                            }
                            ui.add(crate::theme::kit::TextEdit::singleline(&mut c.who).hint_text("Nobody").desired_width(130.0));
                            if !owners.is_empty() {
                                crate::theme::icon_menu(ui, "down", "", |ui| {
                                    for o in &owners {
                                        if crate::theme::btn_any(ui, o).clicked() {
                                            c.who = o.clone();
                                            ui.close();
                                        }
                                    }
                                });
                            }
                        });
                        ui.end_row();
                        ui.label(soft("Start"));
                        ui.horizontal(|ui| date_edit(ui, &mut c.start, "bstart", today));
                        ui.end_row();
                        ui.label(soft("Due"));
                        ui.horizontal(|ui| date_edit(ui, &mut c.due, "bdue", today));
                        ui.end_row();
                        ui.label(soft("Estimate"));
                        ui.add(crate::theme::kit::DragValue::new(&mut c.points).range(0..=999).suffix(" pt"))
                            .on_hover_text("Story points or hours: whatever your team counts in");
                        ui.end_row();
                        ui.label(soft("Parent"));
                        let ptxt = if c.parent == 0 { "None".to_string() } else { name_of(c.parent) };
                        crate::theme::kit::ComboBox::from_id_salt("board_parent")
                            .selected_text(ptxt.chars().take(28).collect::<String>())
                            .width(190.0)
                            .height(320.0)
                            .show_ui(ui, |ui| {
                                crate::theme::kit::selectable_value(ui, &mut c.parent, 0, "None");
                                let mut list: Vec<&(u32, String, u8)> =
                                    others.iter().filter(|o| !children.iter().any(|ch| ch.0 == o.0)).collect();
                                list.sort_by_key(|o| o.2 != 3);
                                for o in list {
                                    crate::theme::kit::selectable_value(
                                        ui,
                                        &mut c.parent,
                                        o.0,
                                        if o.2 == 3 { format!("⚡ {}", o.1) } else { o.1.clone() },
                                    );
                                }
                            });
                        ui.end_row();
                        ui.label(soft("Cover"));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            let mut cv = c.cover.unwrap_or([0, 0, 0]);
                            if swatches(ui, &mut cv) {
                                c.cover = Some(cv);
                            }
                            if c.cover.is_some() && crate::theme::icon_btn(ui, "close", "").on_hover_text("No cover").clicked() {
                                c.cover = None;
                            }
                        });
                        ui.end_row();
                    });
                    ui.add_space(6.0);
                    ui.label(head("LABELS"));
                    ui.horizontal_wrapped(|ui| {
                        for (n, (name, col)) in labels.iter().enumerate() {
                            let on = c.labels.contains(&n);
                            if ui
                                .add(
                                    crate::theme::kit::Button::new(egui::RichText::new(name).color(if on {
                                        crate::theme::TEXT
                                    } else {
                                        rgb(*col)
                                    }))
                                    .fill(if on { rgb(*col).gamma_multiply(0.6) } else { theme::DOCK })
                                    .corner_radius(10.0),
                                )
                                .clicked()
                            {
                                if on {
                                    c.labels.retain(|x| *x != n);
                                } else {
                                    c.labels.push(n);
                                }
                            }
                        }
                        let e = ui.add(
                            crate::theme::kit::TextEdit::singleline(&mut self.new_label)
                                .id(egui::Id::unique("board_new_label"))
                                .hint_text("+ label")
                                .desired_width(80.0),
                        );
                        if e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            add_label = true;
                        }
                    });
                    ui.add_space(6.0);
                    let desc_id = egui::Id::unique(("board_desc", b, id));
                    let desc_focus = ui.ctx().memory(|m| m.has_focus(desc_id));
                    let empty = c.text.trim().is_empty();
                    let editing = self.edit_md || desc_focus || empty;
                    ui.horizontal(|ui| {
                        ui.label(head("DESCRIPTION"));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let mut tab = editing;
                            let preview =
                                ui.add_enabled_ui(!empty, |ui| crate::theme::kit::selectable_value(ui, &mut tab, false, "Preview"));
                            preview.response.on_disabled_hover_text("Nothing to preview yet");
                            let edit = crate::theme::kit::selectable_value(ui, &mut tab, true, "Edit");
                            if preview.inner.clicked() || edit.clicked() {
                                self.edit_md = tab;
                            }
                        });
                    });
                    if editing {
                        ui.add(
                            crate::theme::kit::TextEdit::multiline(&mut c.text)
                                .id(desc_id)
                                .hint_text("Markdown: **bold**, - lists, # headings")
                                .desired_width(f32::INFINITY)
                                .desired_rows(5),
                        );
                    } else {
                        egui::Frame::new().fill(theme::BACKGROUND).corner_radius(6.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            crate::ui::markdown::show(
                                ui,
                                &md::parse(&c.text),
                                &crate::ui::markdown::Look {
                                    size: 13.0,
                                    ink: theme::TEXT,
                                    soft: theme::SEPARATOR,
                                    accent: theme::ACCENT,
                                    panel: theme::CONTROL,
                                },
                            );
                        });
                        ui.spacing_mut().item_spacing = vec2(7.0, 6.0);
                    }
                    ui.add_space(6.0);
                    let done_kids = children.iter().filter(|x| x.2).count();
                    ui.label(head(&if children.is_empty() {
                        "Sub-tasks".to_string()
                    } else {
                        format!("SUB-TASKS  {done_kids}/{}", children.len())
                    }));
                    for (cid, t, done, kind) in &children {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(15.0, 15.0), egui::Sense::hover());
                            paint_kind(ui.painter(), r, *kind);
                            let txt = egui::RichText::new(format!("{}-{cid}  {t}", self.doc.boards[b].key));
                            if ui
                                .add(
                                    crate::theme::kit::Button::new(if *done { txt.strikethrough().color(theme::TEXT_MUTED) } else { txt })
                                        .frame(false),
                                )
                                .on_hover_text("Open")
                                .clicked()
                            {
                                acts.push(Act::Open(b, *cid));
                            }
                        });
                    }
                    let e = ui.add(
                        crate::theme::kit::TextEdit::singleline(&mut self.new_sub)
                            .id(egui::Id::unique("board_new_sub"))
                            .hint_text("Add a sub-task, then Enter")
                            .desired_width(f32::INFINITY),
                    );
                    if e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.new_sub.trim().is_empty() {
                        acts.push(Act::New {
                            b,
                            col: ci,
                            title: std::mem::take(&mut self.new_sub).trim().to_string(),
                            parent: id,
                            lane: None,
                        });
                        e.request_focus();
                    }
                    let c = &mut self.doc.boards[b].columns[ci].cards[i];
                    ui.add_space(6.0);
                    let dn = c.checks.iter().filter(|k| k.0).count();
                    ui.label(head("CHECKLIST"));
                    if !c.checks.is_empty() {
                        ui.add(egui::ProgressBar::new(dn as f32 / c.checks.len() as f32).desired_height(5.0).fill(theme::SUCCESS));
                    }
                    let mut drop = None;
                    let mut shuffle: Option<(usize, usize)> = None;
                    for (n, (done, text)) in c.checks.iter_mut().enumerate() {
                        let row = ui
                            .horizontal(|ui| {
                                let grip = ui
                                    .add(
                                        egui::Label::new(egui::RichText::new("≡").size(crate::theme::text::ICON).color(theme::TEXT_MUTED))
                                            .selectable(false)
                                            .sense(egui::Sense::drag()),
                                    )
                                    .on_hover_text("Drag to reorder");
                                if grip.hovered() || grip.dragged() {
                                    ui.ctx().set_cursor_icon(if grip.dragged() {
                                        egui::CursorIcon::Grabbing
                                    } else {
                                        egui::CursorIcon::Grab
                                    });
                                }
                                grip.dnd_set_drag_payload(CheckDrag(n));
                                crate::theme::kit::checkbox(ui, done, "");
                                if crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                                    drop = Some(n);
                                }
                                ui.add(
                                    crate::theme::kit::TextEdit::singleline(text)
                                        .id(egui::Id::unique(("board_check", b, id, n)))
                                        .desired_width(f32::INFINITY),
                                );
                            })
                            .response;
                        if row.dnd_hover_payload::<CheckDrag>().is_some() {
                            ui.painter().rect_stroke(row.rect, 4.0, Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Outside);
                        }
                        if let Some(from) = row.dnd_release_payload::<CheckDrag>() {
                            shuffle = Some((from.0, n));
                        }
                    }
                    if let Some((from, to)) = shuffle
                        && from != to
                        && from < c.checks.len()
                    {
                        let x = c.checks.remove(from);
                        c.checks.insert(to.min(c.checks.len()), x);
                    }
                    if let Some(n) = drop {
                        c.checks.remove(n);
                    }
                    let e = ui.add(
                        crate::theme::kit::TextEdit::singleline(&mut self.new_check)
                            .id(egui::Id::unique("board_new_check"))
                            .hint_text("Add a step, then Enter")
                            .desired_width(f32::INFINITY),
                    );
                    if e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.new_check.trim().is_empty() {
                        c.checks.push((false, std::mem::take(&mut self.new_check)));
                        e.request_focus();
                    }
                    ui.add_space(6.0);
                    ui.label(head("LINKS"));
                    let mut unblock = None;
                    for x in c.blocks.clone() {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("blocks").small().color(theme::ACCENT));
                            if ui.add(crate::theme::kit::Button::new(name_of(x)).frame(false)).clicked() {
                                acts.push(Act::Open(b, x));
                            }
                            if crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                                unblock = Some(x);
                            }
                        });
                    }
                    if let Some(x) = unblock {
                        c.blocks.retain(|y| *y != x);
                    }
                    for (x, n) in &blocked_by {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("blocked by").small().color(theme::DANGER));
                            if ui.add(crate::theme::kit::Button::new(n).frame(false)).clicked() {
                                acts.push(Act::Open(b, *x));
                            }
                            if crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                                acts.push(Act::Link(b, *x, id, false));
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        let pick = |ui: &mut egui::Ui| -> Option<u32> {
                            let mut r = None;
                            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                                for o in &others {
                                    if crate::theme::btn_any(ui, &o.1).clicked() {
                                        r = Some(o.0);
                                        ui.close();
                                    }
                                }
                            });
                            r
                        };
                        if let Some(x) = crate::theme::kit::menu_button(ui, "+ Blocks…", pick).inner.flatten() {
                            if !c.blocks.contains(&x) {
                                c.blocks.push(x);
                            }
                        }
                        if let Some(x) = crate::theme::kit::menu_button(ui, "+ Blocked by…", pick).inner.flatten() {
                            acts.push(Act::Link(b, x, id, true));
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(head("Work files"));
                    let mut unlink = None;
                    for (n, link) in c.files.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let (label, tip, module) = describe_link(link);
                            if ui.add(crate::theme::kit::Button::new(label).truncate()).on_hover_text(tip).clicked() {
                                match (module, link.strip_prefix("module:")) {
                                    (Some(m), Some(_)) => crate::modules::request_tab(m.tabs[0]),
                                    _ => crate::modules::request_open_file(std::path::Path::new(link)),
                                }
                            }
                            if crate::theme::icon_btn(ui, "close", "Remove the link (the file stays)").clicked() {
                                unlink = Some(n);
                            }
                        });
                    }
                    if let Some(n) = unlink {
                        c.files.remove(n);
                    }
                    let mut add = None;
                    crate::theme::kit::menu_button(ui, "+ Link a file or module…", |ui| {
                        ui.set_min_width(240.0);
                        if let Some(folder) = crate::workspace::current_folder() {
                            let found = crate::workspace::files(&folder);
                            if !found.is_empty() {
                                crate::theme::kit::menu_button(ui, "From this project", |ui| {
                                    egui::ScrollArea::vertical().max_height(320.0).min_scrolled_height(240.0).show(ui, |ui| {
                                        for (_, path, m) in found.iter().take(150) {
                                            if crate::theme::btn_any(
                                                ui,
                                                format!("{}  ·  {}", m.title, path.strip_prefix(&folder).unwrap_or(path).display()),
                                            )
                                            .clicked()
                                            {
                                                add = Some(path.display().to_string());
                                                ui.close();
                                            }
                                        }
                                    });
                                });
                            }
                        }
                        if crate::theme::btn(ui, "Choose a file…").clicked() {
                            crate::ui::files::pick("board_work_file", || {
                                crate::ui::files::Dialog::new().set_title("Link a file to this task")
                            });
                            ui.close();
                        }
                        crate::theme::kit::menu_button(ui, "A module to do it in", |ui| {
                            egui::ScrollArea::vertical().max_height(320.0).min_scrolled_height(240.0).show(ui, |ui| {
                                for m in crate::suite::MODULES.iter().filter(|m| crate::suite::built(m.id)) {
                                    if crate::theme::btn_any(ui, format!("{}  ·  {}", m.title, m.tagline)).clicked() {
                                        add = Some(format!("module:{}", m.id));
                                        ui.close();
                                    }
                                }
                            });
                        });
                    });
                    if let Some(path) = crate::ui::files::take("board_work_file") {
                        add = Some(path.display().to_string());
                    }
                    if let Some(link) = add
                        && !c.files.contains(&link)
                    {
                        c.files.push(link);
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(head("PICTURES"));
                        if crate::theme::small(ui, "Add…").clicked() {
                            self.todo.push("image");
                        }
                        if crate::theme::small(ui, "Paste").on_hover_text("A picture from the clipboard (Ctrl+V)").clicked() {
                            self.todo.push("paste");
                        }
                    });
                    let imgs = c.images.clone();
                    let mut gone = None;
                    ui.horizontal_wrapped(|ui| {
                        for im in imgs {
                            if let Some(t) = self.imgs.get(&im).and_then(|m| m.tex.clone()) {
                                let sz = t.size_vec2();
                                let h = 80.0;
                                let r = ui
                                    .add(
                                        egui::Image::new(&t)
                                            .fit_to_exact_size(vec2(h * sz.x / sz.y.max(1.0), h).min(vec2(ui.available_width(), h)))
                                            .corner_radius(4.0)
                                            .sense(egui::Sense::click()),
                                    )
                                    .on_hover_text("Click to view, right-click to remove");
                                if r.clicked() {
                                    self.pic = Some(im);
                                }
                                if r.secondary_clicked() {
                                    gone = Some(im);
                                }
                            }
                        }
                    });
                    if let Some(im) = gone {
                        c.images.retain(|x| *x != im);
                        self.imgs.remove(&im);
                    }
                    ui.add_space(6.0);
                    ui.label(head(&format!("COMMENTS  {}", c.comments.len())));
                    let mut del = None;
                    for (n, cm) in c.comments.iter().enumerate() {
                        egui::Frame::new().fill(theme::DOCK).corner_radius(6.0).inner_margin(egui::Margin::symmetric(8, 5)).show(
                            ui,
                            |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(short_date(&cm.date, today)).small().color(theme::TEXT_MUTED));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                                            del = Some(n);
                                        }
                                    });
                                });
                                ui.label(&cm.text);
                            },
                        );
                    }
                    if let Some(n) = del {
                        c.comments.remove(n);
                    }
                    ui.add(
                        crate::theme::kit::TextEdit::multiline(&mut self.new_comment)
                            .id(egui::Id::unique("board_new_comment"))
                            .hint_text("Write a comment (Ctrl+Enter)")
                            .desired_rows(2)
                            .desired_width(f32::INFINITY),
                    );
                    if (crate::theme::btn(ui, "Comment").clicked() || ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Enter)))
                        && !self.new_comment.trim().is_empty()
                    {
                        c.comments
                            .push(Comment { date: today.to_string(), text: std::mem::take(&mut self.new_comment).trim().to_string() });
                    }
                    ui.add_space(4.0);
                    egui::CollapsingHeader::new(head(&format!("ACTIVITY  {}", c.log.len()))).id_salt("board_activity").show(ui, |ui| {
                        if !c.created.is_empty() {
                            ui.label(
                                egui::RichText::new(format!("Created {}", short_date(&c.created, today))).small().color(theme::TEXT_MUTED),
                            );
                        }
                        for (d, t) in c.log.iter().rev() {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(short_date(d, today)).small().color(theme::TEXT_MUTED));
                                ui.label(egui::RichText::new(t).small());
                            });
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if crate::theme::btn(ui, "Duplicate").clicked() {
                            acts.push(Act::Cmd("dup"));
                        }
                        if crate::theme::btn(ui, "Archive").clicked() {
                            acts.push(Act::Each(Edit::Archive(true)));
                        }
                        if crate::theme::btn_any(ui, egui::RichText::new("Delete").color(theme::DANGER)).clicked() {
                            acts.push(Act::Cmd("delete"));
                        }
                    });
                });
            },
        );
        if add_label {
            let n = std::mem::take(&mut self.new_label);
            let bd = &mut self.doc.boards[b];
            if let Some(l) = Board::add_label(bd, &n) {
                let c = &mut bd.columns[ci].cards[i];
                if !c.labels.contains(&l) {
                    c.labels.push(l);
                }
            }
        }
    }
    fn bulk_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let b = self.pb;
        let all = self.picked_ids();
        let n = all.len();

        crate::ui::dock::movable::movable(
            ui,
            "board_bulk",
            crate::ui::dock::Edge::Right,
            crate::theme::size::DOCK_WIDE,
            &dock_spec("board_bulk", BULK_TAB),
            Default::default(),
            |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let soft = |t: &str| egui::RichText::new(t).color(theme::TEXT_SECONDARY);
                    let bd = &self.doc.boards[b];
                    let (kn, pn) = (bd.kind_names(), bd.prio_names());
                    let cards: Vec<&Card> = all.iter().filter_map(|id| card(bd, *id)).collect();
                    ui.label(
                        egui::RichText::new(format!("{n} CARDS PICKED"))
                            .font(egui::FontId::new(crate::theme::text::BODY, theme::logo_font()))
                            .color(theme::TEXT_MUTED),
                    );
                    ui.add_space(6.0);
                    ui.label(soft("Status"));
                    ui.horizontal_wrapped(|ui| {
                        for (k, col) in bd.columns.iter().enumerate() {
                            if crate::theme::small(ui, &col.name).clicked() {
                                acts.push(Act::Move { b, ids: all.clone(), to: b, col: k, before: None, lane: None });
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(soft("Priority"));
                        for k in (0..5u8).rev() {
                            let on = cards.iter().all(|c| c.priority == k);
                            let r = ui
                                .add_sized(
                                    [26.0, 22.0],
                                    crate::theme::kit::Button::new("    ")
                                        .wrap_mode(egui::TextWrapMode::Extend)
                                        .selected(on)
                                        .min_size(vec2(26.0, 22.0)),
                                )
                                .on_hover_text(pn[k as usize].as_str());
                            paint_prio(ui.painter(), r.rect, k);
                            if r.clicked() {
                                acts.push(Act::Each(Edit::Prio(k)));
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(soft("Type"));
                        for (k, t) in kn.iter().enumerate() {
                            let on = cards.iter().all(|c| c.kind == k as u8);
                            let r = ui
                                .add_sized(
                                    [26.0, 22.0],
                                    crate::theme::kit::Button::new("    ")
                                        .wrap_mode(egui::TextWrapMode::Extend)
                                        .selected(on)
                                        .min_size(vec2(26.0, 22.0)),
                                )
                                .on_hover_text(t.as_str());
                            paint_kind(ui.painter(), Rect::from_center_size(r.rect.center(), vec2(15.0, 15.0)), k as u8);
                            if r.clicked() {
                                acts.push(Act::Each(Edit::Kind(k as u8)));
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.label(soft("Labels (click: on for all, again: off for all)"));
                    ui.horizontal_wrapped(|ui| {
                        for (k, (nm, col)) in bd.labels.iter().enumerate() {
                            let have = cards.iter().filter(|c| c.labels.contains(&k)).count();
                            let txt = if have > 0 && have < n { format!("{nm} ({have})") } else { nm.clone() };
                            if crate::theme::kit::selectable_label(ui, have == n, egui::RichText::new(txt).color(rgb(*col))).clicked() {
                                acts.push(Act::Each(Edit::Label(k, have != n)));
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(soft("Owner"));
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut self.bulk_who).desired_width(120.0));
                        if crate::theme::small(ui, "Set").clicked() {
                            acts.push(Act::Each(Edit::Who(self.bulk_who.trim().to_string())));
                        }
                    });
                    let today = today_s();
                    ui.horizontal(|ui| {
                        ui.label(soft("Due"));
                        date_edit(ui, &mut self.bulk_due, "bbulkdue", &today);
                        let ok = self.bulk_due.is_empty() || crate::util::time::is_date(&self.bulk_due);
                        if ui
                            .add_enabled(ok, crate::theme::kit::Button::new("Set").small())
                            .on_disabled_hover_text("Write a full date, or leave it empty")
                            .clicked()
                        {
                            acts.push(Act::Each(Edit::Due(self.bulk_due.clone())));
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(soft("Estimate"));
                        for p in [0u32, 1, 2, 3, 5, 8, 13] {
                            if crate::theme::small(ui, if p == 0 { "–".to_string() } else { p.to_string() }).clicked() {
                                acts.push(Act::Each(Edit::Points(p)));
                            }
                        }
                    });
                    let epics: Vec<(u32, String)> = bd
                        .columns
                        .iter()
                        .flat_map(|c| c.cards.iter())
                        .filter(|c| c.kind == 3 && !all.contains(&c.id))
                        .map(|c| (c.id, format!("{}  {}", key(bd, c.id), c.title)))
                        .collect();
                    if !epics.is_empty() {
                        ui.horizontal(|ui| {
                            ui.label(soft("Epic"));
                            crate::theme::kit::menu_button(ui, "Set…", |ui| {
                                if crate::theme::btn(ui, "None").clicked() {
                                    acts.push(Act::Each(Edit::Parent(0)));
                                    ui.close();
                                }
                                for (id, t) in &epics {
                                    if crate::theme::btn_any(ui, t).clicked() {
                                        acts.push(Act::Each(Edit::Parent(*id)));
                                        ui.close();
                                    }
                                }
                            });
                        });
                    }
                    if self.doc.boards.len() > 1 {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(soft("Board"));
                            for (k, o) in self.doc.boards.iter().enumerate() {
                                if k != b && crate::theme::small(ui, format!("{} {}", o.icon, o.name)).clicked() {
                                    acts.push(Act::Move { b, ids: all.clone(), to: k, col: 0, before: None, lane: None });
                                }
                            }
                        });
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if crate::theme::btn(ui, "Duplicate").clicked() {
                            acts.push(Act::Cmd("dup"));
                        }
                        if crate::theme::btn(ui, "Archive").clicked() {
                            acts.push(Act::Each(Edit::Archive(true)));
                        }
                        if crate::theme::btn_any(ui, egui::RichText::new(format!("Delete {n}")).color(theme::DANGER)).clicked() {
                            acts.push(Act::Cmd("delete"));
                        }
                        if crate::theme::btn(ui, "Clear").on_hover_text("Esc").clicked() {
                            acts.push(Act::Cmd("close"));
                        }
                    });
                });
            },
        );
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
        // Read before the window draws: a menu that Esc closes this frame must not take the window with it.
        if !egui::Popup::is_any_open(ctx) && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.settings = None;
            self.confirm_del = None;
            return;
        }
        let screen = ctx.content_rect();
        let tall = (screen.height() - 120.0).max(200.0);
        let window = egui::Window::new("Board settings")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(screen.center());
        window.show(ctx, |ui| {
            egui::ScrollArea::vertical().max_height(tall).min_scrolled_height(tall).show(ui, |ui| {
                ui.set_width(470.0);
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
                    crate::theme::kit::menu_button(
                        ui,
                        egui::RichText::new(if bd.icon.is_empty() { "None" } else { bd.icon.as_str() }).size(crate::theme::text::ICON),
                        |ui| {
                            icon_grid(ui, &mut bd.icon, true);
                        },
                    );
                    ui.end_row();
                    ui.label("Colour");
                    ui.horizontal_wrapped(|ui| {
                        swatches(ui, &mut bd.color);
                    });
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
                        crate::theme::kit::color_edit_button_srgb(ui, col).on_hover_text("Pick any colour");
                        ui.add(crate::theme::kit::TextEdit::singleline(name).desired_width(200.0));
                        if crate::theme::icon_btn(ui, "close", "").on_hover_text("Delete this label from every card").clicked() {
                            del_label = Some(n);
                        }
                    });
                }
                ui.horizontal(|ui| {
                    let e = ui.add(
                        crate::theme::kit::TextEdit::singleline(&mut self.new_label)
                            .hint_text("New label, then Enter")
                            .desired_width(200.0),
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
                                .custom_formatter(|v, _| if v == 0.0 { "no limit".into() } else { format!("{v} cards") })
                                .custom_parser(|s| s.trim_end_matches(" cards").trim().parse().ok().or(Some(0.0))),
                        )
                        .on_hover_text("WIP limit: the most cards this column should hold (0 = no limit)");
                        crate::theme::kit::color_edit_button_srgb(ui, &mut col.color).on_hover_text("Pick any colour");
                        ui.horizontal(|ui| {
                            if ci > 0 && crate::theme::icon_btn(ui, "left", "").on_hover_text("Move left").clicked() {
                                col_op = Some((ci, -1));
                            }
                            if ci + 1 < n_cols && crate::theme::icon_btn(ui, "right", "").on_hover_text("Move right").clicked() {
                                col_op = Some((ci, 1));
                            }
                        });
                        if n_cols > 1
                            && crate::theme::icon_btn(ui, "close", "")
                                .on_hover_text("Delete column (cards move to its neighbour)")
                                .clicked()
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
                    egui::RichText::new("Types")
                        .font(egui::FontId::new(crate::theme::text::SMALL, theme::semibold()))
                        .color(theme::TEXT_MUTED),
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
                ui.horizontal(|ui| {
                    if n_boards > 1 {
                        if self.confirm_del == Some(k) {
                            if crate::theme::btn_any(
                                ui,
                                egui::RichText::new("Really delete this board and its cards?").color(theme::DANGER),
                            )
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
    fn tab_strip(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let mut close = None;
        let mut right = None;
        egui::ScrollArea::horizontal().id_salt("board_tabs_scroll").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (slot, &b) in self.open.clone().iter().enumerate() {
                    let Some(bd) = self.doc.boards.get(b) else { continue };
                    let on = self.active == b;
                    let side = self.split == Some(b);
                    let r = ui
                        .scope_builder(egui::UiBuilder::new().sense(egui::Sense::click()), |ui| {
                            egui::Frame::new()
                                .fill(if on || side { theme::CONTROL } else { theme::DOCK })
                                .corner_radius(egui::CornerRadius { nw: 7, ne: 7, sw: 0, se: 0 })
                                .inner_margin(egui::Margin { left: 10, right: 6, top: 5, bottom: 5 })
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        if !bd.icon.is_empty() {
                                            ui.label(egui::RichText::new(&bd.icon).size(crate::theme::text::BODY));
                                        }
                                        ui.label(
                                            egui::RichText::new(&bd.name)
                                                .font(egui::FontId::new(crate::theme::text::BODY, theme::semibold()))
                                                .color(if on || side { theme::TEXT } else { theme::TEXT_SECONDARY }),
                                        );
                                        let n: usize = bd
                                            .columns
                                            .iter()
                                            .filter(|c| c.state < 3)
                                            .map(|c| c.cards.iter().filter(|x| !x.archived).count())
                                            .sum();
                                        ui.label(egui::RichText::new(n.to_string()).small().color(theme::TEXT_MUTED))
                                            .on_hover_text("Open cards");
                                        if self.open.len() > 1
                                            && ui
                                                .add(
                                                    crate::theme::kit::Button::new(egui::RichText::new("×").color(theme::TEXT_MUTED))
                                                        .frame(false),
                                                )
                                                .on_hover_text("Close the tab (the board stays in the file: reopen it from Boards)")
                                                .clicked()
                                        {
                                            close = Some(slot);
                                        }
                                    });
                                });
                        })
                        .response;
                    if on || side {
                        ui.painter().rect_filled(
                            Rect::from_min_size(pos2(r.rect.min.x, r.rect.max.y - 2.5), vec2(r.rect.width(), 2.5)),
                            0.0,
                            rgb(bd.color),
                        );
                    }
                    if r.clicked() {
                        if side {
                            self.split = Some(self.active);
                        }
                        self.active = b;
                    }
                    if r.double_clicked() {
                        self.settings = Some(b);
                    }
                    r.context_menu(|ui| {
                        if crate::theme::btn(ui, "Board settings…").clicked() {
                            self.settings = Some(b);
                            ui.close();
                        }
                        if !on && crate::theme::btn(ui, "Show on the right").clicked() {
                            right = Some(b);
                            ui.close();
                        }
                        if crate::theme::btn(ui, "Duplicate board").clicked() {
                            self.active = b;
                            acts.push(Act::Cmd("dupboard"));
                            ui.close();
                        }
                        if self.open.len() > 1 && crate::theme::btn(ui, "Close tab").clicked() {
                            close = Some(slot);
                            ui.close();
                        }
                    });
                }
                if crate::theme::icon_btn(ui, "plus", "").on_hover_text("New board").clicked() {
                    acts.push(Act::Cmd("board"));
                }
                crate::theme::kit::menu_button(ui, "Boards ▾", |ui| {
                    ui.label(egui::RichText::new("Every board in this file").small().color(theme::TEXT_MUTED));
                    for (k, bd) in self.doc.boards.iter().enumerate() {
                        let is_open = self.open.contains(&k);
                        if ui.add(crate::theme::kit::Button::new(format!("{} {}", bd.icon, bd.name)).selected(is_open)).clicked() {
                            if !is_open {
                                self.open.push(k);
                            }
                            self.active = k;
                            ui.close();
                        }
                    }
                    ui.separator();
                    if crate::theme::btn(ui, "New board").clicked() {
                        acts.push(Act::Cmd("board"));
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Open boards from a file…").clicked() {
                        acts.push(Act::Cmd("import"));
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Save this board as a file…").clicked() {
                        acts.push(Act::Cmd("exportboard"));
                        ui.close();
                    }
                });
            });
        });
        if let Some(s) = close {
            let b = self.open.remove(s);
            if self.split == Some(b) {
                self.split = None;
            }
            if self.active == b {
                self.active = self.open[s.min(self.open.len() - 1)];
                if self.split == Some(self.active) {
                    self.split = None;
                }
            }
        }
        if let Some(b) = right {
            self.split = Some(b);
        }
    }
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
        "board"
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
        if !typing {
            let find = ctx.input_mut(|i| {
                if i.consume_key(egui::Modifiers::COMMAND, egui::Key::A) {
                    self.todo.push("selall");
                }
                if i.consume_key(egui::Modifiers::COMMAND, egui::Key::D) && !self.picked.is_empty() {
                    self.todo.push("dup");
                }
                if i.consume_key(egui::Modifiers::CTRL, egui::Key::Tab) {
                    self.todo.push("nextboard");
                }
                if i.key_pressed(egui::Key::Escape) {
                    self.picked.clear();
                }
                if i.key_pressed(egui::Key::Delete) && !self.picked.is_empty() {
                    self.todo.push("delete");
                }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::N) {
                    self.todo.push("card");
                }
                let slash = i.consume_key(egui::Modifiers::NONE, egui::Key::Slash);
                if slash {
                    i.events.retain(|e| !matches!(e, egui::Event::Text(_)));
                }
                slash
            });
            if find {
                ctx.memory_mut(|m| m.request_focus(egui::Id::unique("board_filter")));
            }
        }
        let f = self.flt();
        if let Some(id) = self.pic {
            let mut open = true;
            if let Some(t) = self.imgs.get(&id).and_then(|m| m.tex.clone()) {
                egui::Window::new("Picture")
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(true)
                    .default_size(vec2(crate::theme::size::WINDOW_PICTURE.0, crate::theme::size::WINDOW_PICTURE.1))
                    .show(&ctx, |ui| {
                        ui.add(egui::Image::new(&t).shrink_to_fit());
                    });
            } else {
                open = false;
            }
            if !open {
                self.pic = None;
            }
        }
        self.settings_window(&ctx);
        self.live_sync(&ctx);
        egui::Panel::top("board_tabs")
            .frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(egui::Margin { left: 10, right: 10, top: 6, bottom: 0 }))
            .show(ui, |ui| self.tab_strip(ui, &mut acts));
        let bd = &self.doc.boards[self.active.min(nb - 1)];
        let kn_f = bd.kind_names();
        let mut owners: Vec<String> = bd
            .columns
            .iter()
            .flat_map(|c| c.cards.iter())
            .map(|c| c.who.trim().to_string())
            .filter(|w| !w.is_empty())
            .chain(crate::team::load().names())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        owners.sort();
        let can_split = self.open.len() > 1;
        let mut split_click = false;
        let view = self.view;
        let mut new_card = false;
        let mut more: Option<&'static str> = None;
        theme::top_bar(
            ui,
            "board",
            |ui| {
                theme::segmented(
                    ui,
                    &mut self.view,
                    &[
                        (View::Board, "Board", "Columns of cards"),
                        (View::List, "List", "Every card in one table"),
                        (View::Calendar, "Calendar", "Cards on their due dates"),
                        (View::Roadmap, "Roadmap", "Dated cards as bars over time, with what waits for what; drag to change dates"),
                        (View::Archive, "Archive", "Archived cards"),
                    ],
                );
                ui.add_space(4.0);
                ui.add(
                    crate::theme::kit::TextEdit::singleline(&mut self.filter)
                        .id(egui::Id::unique("board_filter"))
                        .hint_text("Search  (/)")
                        .desired_width(170.0),
                )
                .on_hover_text("Text, key (KLN-12), owner or label");
                if let Some(me) = crate::team::load().mine().map(|m| m.name.clone()) {
                    let on = self.quick.who.eq_ignore_ascii_case(&me);
                    if theme::icon_text_button(ui, "pose", "My cards", on, "Show only the cards with your name").clicked() {
                        self.quick.who = if on { String::new() } else { me };
                    }
                }
                let q = &mut self.quick;
                let n = [q.overdue, q.soon, q.high, q.blocked, q.hide_done].iter().filter(|x| **x).count()
                    + (!q.who.is_empty()) as usize
                    + (q.kinds != 0) as usize;
                let r = theme::icon_text_button(
                    ui,
                    "filter",
                    &if n == 0 { "Filter".to_string() } else { format!("Filter · {n}") },
                    n > 0,
                    "Show only some cards: overdue, due soon, high priority, blocked, by owner or type",
                );
                egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    ui.set_min_width(230.0);
                    theme::section(ui, "Show only");
                    for (on, t, tip) in [
                        (&mut q.overdue, "Overdue", "Due date passed, not done"),
                        (&mut q.soon, "Due soon", "Due in the next 7 days"),
                        (&mut q.high, "High and urgent", "High and urgent priority"),
                        (&mut q.blocked, "Blocked", "Held up by an open card"),
                    ] {
                        crate::theme::kit::checkbox(ui, on, t).on_hover_text(tip);
                    }
                    crate::forge_ui::toggle(ui, &mut q.hide_done, "Hide done cards", "Hide cards in done columns");
                    if !owners.is_empty() {
                        theme::section(ui, "Owner");
                        crate::theme::kit::ComboBox::from_id_salt("board_who")
                            .selected_text(if q.who.is_empty() { "Anyone".to_string() } else { q.who.clone() })
                            .width(160.0)
                            .show_ui(ui, |ui| {
                                crate::theme::kit::selectable_value(ui, &mut q.who, String::new(), "Anyone");
                                for o in &owners {
                                    crate::theme::kit::selectable_value(ui, &mut q.who, o.clone(), o);
                                }
                            });
                    }
                    theme::section(ui, "Type");
                    for (k, t) in kn_f.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(15.0, 15.0), egui::Sense::hover());
                            paint_kind(ui.painter(), r, k as u8);
                            let mut on = q.kinds & (1 << k) != 0;
                            if crate::theme::kit::checkbox(ui, &mut on, t.as_str()).changed() {
                                q.kinds ^= 1 << k;
                            }
                        });
                    }
                    ui.separator();
                    if ui
                        .add_enabled(n > 0, crate::theme::kit::Button::new("Clear filters"))
                        .on_disabled_hover_text("No filters are on")
                        .clicked()
                    {
                        *q = Quick::default();
                        ui.close();
                    }
                });
                if n > 0 || !self.filter.is_empty() {
                    if theme::quiet_button(ui, "Clear", "Clear the search and every filter").clicked() {
                        self.quick = Quick::default();
                        self.filter.clear();
                    }
                }
            },
            |ui| {
                if theme::primary_button(ui, "plus", "New card", "A new card in the picked card's column, or the first column (N)")
                    .clicked()
                {
                    new_card = true;
                }
                theme::more_menu(ui, "Board", |ui| {
                    let mut item = |ui: &mut egui::Ui, t: &str, id: &'static str| {
                        if crate::theme::btn_any(ui, t).clicked() {
                            more = Some(id);
                            ui.close();
                        }
                    };
                    item(ui, "Board settings…", "settings");
                    item(ui, "New board", "board");
                    item(ui, "Duplicate board", "dupboard");
                    ui.separator();
                    item(ui, "Export cards as CSV…", "csv");
                    item(ui, "Save this board as a file…", "exportboard");
                    item(ui, "Open boards from a file…", "import");
                    ui.separator();
                    item(ui, "Keep this board in a live file…", "livesave");
                    item(ui, "Open a live board file…", "liveopen");
                    if !self.doc.boards[self.active.min(self.doc.boards.len() - 1)].link.is_empty() {
                        item(ui, "Stop keeping this board in a file", "liveoff");
                    }
                });
                let r = theme::quiet_button(ui, "Display", "Swimlanes and what the cards show");
                egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    ui.set_min_width(200.0);
                    if view == View::Board {
                        theme::section(ui, "Swimlanes");
                        crate::theme::kit::ComboBox::from_id_salt("board_group")
                            .selected_text(GROUPS[self.group as usize % GROUPS.len()])
                            .width(170.0)
                            .show_ui(ui, |ui| {
                                for (k, g) in GROUPS.iter().enumerate() {
                                    crate::theme::kit::selectable_value(ui, &mut self.group, k as u8, *g);
                                }
                            });
                    }
                    theme::section(ui, "On cards");
                    let s = &mut self.show;
                    crate::forge_ui::toggle(ui, &mut s.key, "Keys", "");
                    crate::forge_ui::toggle(ui, &mut s.labels, "Labels", "");
                    crate::forge_ui::toggle(ui, &mut s.dates, "Due dates", "");
                    crate::forge_ui::toggle(ui, &mut s.who, "Owners", "");
                    crate::forge_ui::toggle(ui, &mut s.points, "Estimates", "");
                    crate::forge_ui::toggle(ui, &mut s.checks, "Checklists", "");
                    crate::forge_ui::toggle(ui, &mut s.pics, "Pictures", "");
                });
                let on = self.split.is_some();
                if ui
                    .add_enabled(
                        can_split,
                        crate::theme::kit::Button::new("Split").selected(on).frame_when_inactive(false).min_size(vec2(0.0, 28.0)),
                    )
                    .on_disabled_hover_text("Open a second board to split the view")
                    .on_hover_text("Show two open boards side by side; drag cards between them")
                    .on_disabled_hover_text("Open a second board first")
                    .clicked()
                {
                    split_click = true;
                }
            },
        );
        if new_card {
            acts.push(Act::Cmd("card"));
        }
        if let Some(m) = more {
            acts.push(Act::Cmd(m));
        }
        if split_click {
            self.split = if self.split.is_some() { None } else { self.open.iter().copied().find(|b| *b != self.active) };
        }
        let today = f.today.clone();
        if self.picked.len() > 1 {
            self.bulk_panel(ui, &mut acts);
        } else if let Some((b, id)) = self.focus() {
            self.card_panel(ui, b, id, &today, &mut acts);
        }
        if self.deleted.as_ref().is_some_and(|d| self.doc.boards.get(d.b) != Some(&d.after)) {
            self.deleted = None;
        }
        let mut undo = false;
        if let Some(d) = &self.deleted {
            egui::Panel::bottom("board_deleted")
                .frame(egui::Frame::new().fill(theme::DOCK).inner_margin(egui::Margin::symmetric(10, 6)))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(&d.what);
                        undo = crate::theme::btn(ui, "Undo").clicked();
                    });
                });
        }
        if undo {
            self.undo_delete();
        }
        let mut zones = vec![];
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(egui::Margin::same(10))).show(
            ui,
            |ui| {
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
                                ui.label(
                                    egui::RichText::new(format!("{} {}", bd.icon, bd.name))
                                        .font(egui::FontId::new(crate::theme::text::BODY, theme::semibold()))
                                        .color(rgb(bd.color)),
                                );
                                if k == 1 && crate::theme::icon_btn(ui, "close", "").on_hover_text("Close the right side").clicked() {
                                    self.split = None;
                                }
                            });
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
            },
        );
        let (pointer, released) = ctx.input(|i| (i.pointer.interact_pos(), i.pointer.any_released()));
        if let (Some((fb, id)), Some(pos)) = (self.drag, pointer) {
            let ids = if self.pb == fb && self.picked.contains(&id) { self.picked_ids() } else { vec![id] };
            if let Some(c) = self.doc.boards.get(fb).and_then(|bd| card(bd, id)) {
                let t = if ids.len() > 1 { format!("{} cards", ids.len()) } else { c.title.clone() };
                let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("board_drag")));
                let g = p.layout_no_wrap(t, egui::FontId::proportional(crate::theme::text::BODY), theme::TEXT);
                let r = Rect::from_min_size(pos + vec2(12.0, 8.0), g.size() + vec2(18.0, 12.0));
                p.rect_filled(r, 6.0, theme::SELECTED);
                p.rect_stroke(r, 6.0, Stroke::new(1.0, theme::ACCENT_FILL), egui::StrokeKind::Inside);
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
        for t in std::mem::take(&mut self.todo) {
            self.run(t);
        }
        if self.doc != self.seen {
            self.rev += 1;
            self.seen = self.doc.clone();
        }
    }
    fn help(&self) -> &'static str {
        "Boards: each tab is a board in this file. + makes one, × closes the tab (Boards ▾ reopens it), double-click a tab for its settings (name, key, icon, colour, labels, columns)\nSplit shows two open boards side by side; drag cards between them. Ctrl+Tab goes to the next board\nDrag a card to another column, or up and down; drag a picked card to move every picked card\nClick a card to edit it on the right: type, status, priority, owner, start and due dates, estimate, parent (epic), cover, labels, description (Markdown), sub-tasks, checklist, links (blocks / blocked by), pictures, comments, activity\nCtrl+click picks more cards, Shift+click a run, Ctrl+A every card showing; then change them together on the right\nRight-click a card for status, priority, type, label, move to board, duplicate (Ctrl+D), copy key, archive, delete (Del)\nN new card, / filter, Esc clear the pick\nColumn ⋯ menu: state (done columns finish cards), colour, WIP limit, sort, fold, move, delete\nSwimlanes group the board by owner, priority, type, epic or label; dropping into a lane sets that value\nQuick filters: overdue, due soon, high+, blocked, hide done, owner, types\nList sorts by any heading; Calendar shows cards by due date (drop on a day to set it); Archive holds archived cards\nPictures: paste with Ctrl+V or Add… in the card; click one to view it, right-click to remove"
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
    fn commands(&self) -> Vec<(String, String)> {
        [
            ("New card", "card"),
            ("New column", "column"),
            ("New board", "board"),
            ("Board settings", "settings"),
            ("Export cards as CSV", "csv"),
            ("Open boards from a file", "import"),
            ("Save this board as a file", "exportboard"),
            ("Keep this board in a live file", "livesave"),
            ("Open a live board file", "liveopen"),
        ]
        .iter()
        .map(|(l, i)| (l.to_string(), i.to_string()))
        .collect()
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) =
            ["card", "column", "board", "settings", "csv", "import", "exportboard", "livesave", "liveopen"].iter().find(|t| **t == id)
        {
            self.todo.push(t);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/board/tabs/board/tests.rs"]
mod tests;
