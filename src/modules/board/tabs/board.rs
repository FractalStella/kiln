use crate::ui::background::Pending;
use crate::ui::colour;
use crate::ui::date::{MONTHS, shift, short as short_date, today as today_s};
use crate::ui::dialog::{self, Answer, Dialog};
use crate::{
    modules::{Level, Tab, TabCtx, notify},
    theme,
};
use eframe::egui::{self, Color32, Rect, Stroke, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};

/// A board that a card is on, and the number of the card.
type CardAt = (usize, u32);

#[derive(Clone, Copy, PartialEq)]
enum View {
    Board,
    List,
    Calendar,
    Roadmap,
    Archive,
}
#[path = "board/actions.rs"]
pub(crate) mod actions;
#[path = "board/bars.rs"]
mod bars;
#[path = "board/bulk.rs"]
mod bulk;
#[path = "board/calendar.rs"]
mod calendar;
#[path = "board/card.rs"]
mod card;
#[path = "board/cards.rs"]
mod cards;
#[path = "board/columns.rs"]
mod columns;
#[path = "board/docks.rs"]
mod docks;
#[path = "board/fields.rs"]
mod fields;
#[path = "board/files.rs"]
mod files;
#[path = "board/filter.rs"]
mod filter;
#[path = "board/list.rs"]
mod list;
#[path = "board/live.rs"]
mod live;
#[path = "board/marks.rs"]
mod marks;
#[path = "board/model.rs"]
mod model;
#[path = "board/panel.rs"]
mod panel;
#[path = "board/pictures.rs"]
mod pictures;
#[path = "board/roadmap.rs"]
mod roadmap;
#[path = "board/sample.rs"]
mod sample;
#[path = "board/settings.rs"]
mod settings;
#[path = "board/share.rs"]
mod share;
#[path = "board/share_window.rs"]
mod share_window;
#[path = "board/table.rs"]
mod table;
#[path = "board/undo.rs"]
mod undo;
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
    /// The day it was taken from, in the Calendar.
    Drag(usize, u32, Option<String>),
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
        /// Not when a click elsewhere added it: that click picks what it is on.
        pick: bool,
    },
    Each(Edit),
    /// The picked cards to a column of their own board.
    Status(usize),
    Link(usize, u32, u32, bool),
    ColOp(usize, usize, ColOp),
    Cmd(&'static str),
    /// The card panel large in the middle, or back at the side.
    Large,
    /// Dropped on a day of the Calendar, so many days from where they were taken.
    Day {
        b: usize,
        ids: Vec<u32>,
        day: String,
        by: Option<i64>,
    },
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
    /// Off the public page, or on it.
    Hide(bool),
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
/// The card that is being dragged, with those picked beside it.
struct Dragged {
    at: CardAt,
    /// The day it was taken from, in the Calendar.
    day: Option<String>,
}
pub struct Board {
    doc: Doc,
    past: undo::Past,
    open: Vec<usize>,
    active: usize,
    split: Option<usize>,
    pb: usize,
    picked: Vec<u32>,
    drag: Option<Dragged>,
    filter: String,
    quick: Quick,
    view: View,
    group: u8,
    show: Show,
    sort: (usize, bool),
    month: (i32, u32),
    folded_lanes: HashSet<String>,
    /// For each side of the view and each board.
    roadmap: HashMap<(usize, usize), roadmap::Roadmap>,
    drafts: HashMap<CardAt, panel::Draft>,
    asked: pictures::Asked,
    new_label: String,
    quick_add: Option<(usize, usize, Option<String>, String)>,
    /// The card panel was brought up for the picked cards: once the user closes it, they are let go.
    panel_up: bool,
    /// The card to scroll into view, once the panel has taken its room beside the columns.
    reveal: Option<u32>,
    /// A card made outside the columns: its panel opens with the keys in the title.
    name_it: Option<u32>,
    props: panel::Props,
    imgs: HashMap<u32, Img>,
    /// The files that are being opened, in the order they were picked.
    coming: VecDeque<Option<Pending<files::Opened>>>,
    pic: Option<u32>,
    settings: Option<usize>,
    confirm_del: Option<usize>,
    deleted: Option<Deleted>,
    todo: Vec<&'static str>,
    /// The format picked in the Export card: the id of the action that writes it.
    export_format: &'static str,
    live: live::LiveFiles,
    shares: share::Shares,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Board::fresh())
}

use crate::ui::egui_util::rgb;
use crate::util::text::{free_name, numbered_name};
use crate::util::time::{days, ymd};
use card::{card_menu, card_ui};
use filter::{Flt, Quick, archived_rows, hidden_note, shows};
use marks::{AVATAR, avatar, kind_badge, paint_avatar, paint_kind, paint_prio, prio_icon};
pub use model::STATES;
use model::*;
use pictures::Img;

impl Board {
    fn fresh() -> Board {
        let (y, m, _) = crate::util::time::today();
        Board {
            doc: Doc::default(),
            past: undo::Past::new(&Doc::default(), 0),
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
            new_label: String::new(),
            quick_add: None,
            panel_up: false,
            reveal: None,
            name_it: None,
            props: Default::default(),
            roadmap: HashMap::new(),
            drafts: HashMap::new(),
            asked: Default::default(),
            imgs: HashMap::new(),
            coming: VecDeque::new(),
            pic: None,
            settings: None,
            confirm_del: None,
            deleted: None,
            todo: vec![],
            export_format: "",
            live: live::LiveFiles::load(),
            shares: share::Shares::load(),
        }
    }
    fn focus(&self) -> Option<CardAt> {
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
    /// Keeps what is open and picked to the boards and cards there are.
    fn settle(&mut self) {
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
    }
    fn flt(&self) -> Flt {
        let today = today_s();
        Flt { text: self.filter.trim().to_lowercase(), q: self.quick.clone(), soon: shift(&today, 7), today }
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
                    let id = self.new_card(b, col, "", 0, None);
                    self.fit_filter(b, id);
                    self.name_it = Some(id);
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
            "image" => {
                self.asked.pictures = self.focus();
                crate::ui::files::pick_many("board_imgs", || {
                    crate::ui::files::Dialog::new().set_title("Pictures for this card").add_filter("Pictures", &crate::imgfmt::EXTS)
                });
            }
            "import" => crate::ui::files::pick_many("board_import", || {
                crate::ui::files::Dialog::new().set_title("Open boards from another file").add_filter("Kiln board", &["kboard", "kiln"])
            }),
            "exportboard" => {
                let e = files::own_file(self.doc.boards[b].clone(), self.doc.next_img, &self.imgs);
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
                self.live.target = Some(b);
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
            "liveoff" => self.stop_live(b),
            "share" => self.shares.open(b),
            "selall" => {
                self.picked = self.showing(b);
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
                self.active = crate::ui::open_items::step(&self.open, Some(&self.active), 1).unwrap_or(self.active);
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
                Act::Drag(b, id, day) => {
                    if !(self.pb == b && self.picked.contains(&id)) {
                        self.pb = b;
                        self.picked = vec![id];
                    }
                    self.drag = Some(Dragged { at: (b, id), day });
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
                Act::New { b, col, title, parent, lane, pick } => {
                    let id = self.new_card(b, col, &title, parent, lane.as_deref());
                    if parent == 0 {
                        self.fit_filter(b, id);
                    }
                    if pick {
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
                Act::Day { b, ids, day, by } => {
                    for id in ids {
                        if let Some(c) = card_mut(&mut self.doc.boards[b], id) {
                            move_dates(c, by, &day);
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
                        ColOp::Delete => bd.remove_column(ci),
                        ColOp::SortPrio => bd.columns[ci].cards.sort_by(|a, b| b.priority.cmp(&a.priority)),
                        ColOp::SortDue => {
                            bd.columns[ci].cards.sort_by_key(|c| if c.due.is_empty() { "9999".to_string() } else { c.due.clone() })
                        }
                    }
                }
                Act::Cmd("copykey") => {
                    let bd = &self.doc.boards[self.pb];
                    let t: Vec<String> = self
                        .picked_ids()
                        .iter()
                        .filter_map(|id| card(bd, *id).map(|c| format!("{} {}", key(bd, c.id), c.name())))
                        .collect();
                    ctx.copy_text(t.join("\n"));
                    notify(Level::Info, "Copied");
                }
                Act::Cmd(c) => self.run(c),
            }
        }
    }
}

impl Tab for Board {
    fn undo_step(&mut self, redo: bool) -> bool {
        self.step_board(redo);
        true
    }
    fn undo_next(&self, redo: bool) -> crate::modules::UndoNext {
        self.past.next(redo)
    }
    fn id(&self) -> &'static str {
        actions::TAB
    }
    fn run(&mut self, action: &crate::ui::actions::Action, _cx: &mut TabCtx) {
        self.todo.push(action.id);
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        self.fill_sample();
    }
    fn while_hidden(&mut self, ctx: &egui::Context) {
        self.live_sync(ctx);
        self.share_sync(ctx);
    }
    fn menus(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.shell_menu(ui);
    }
    fn bar_end(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.export_card(ui);
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        let command = |key| ctx.input(|i| i.modifiers.command && i.key_pressed(key));
        if !ctx.text_edit_focused() {
            let redo = ctx.input(|i| i.modifiers.shift);
            if command(egui::Key::Z) {
                self.step_board(redo);
            } else if command(egui::Key::Y) {
                self.step_board(true);
            }
        }
        self.share_file(crate::modules::project_path());
        self.take_mail();
        self.take_files();
        let ids: Vec<u32> = self.imgs.keys().copied().collect();
        for id in ids {
            self.tex(&ctx, id);
        }
        self.settle();
        let (paste_img, paste_key) = ctx.input(|i| {
            (i.events.iter().any(|e| matches!(e, egui::Event::PasteImage(_))), i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))))
        });
        let paste_key = paste_key || command(egui::Key::V);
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
        let covered = self.pic.is_some() || self.settings.is_some() || self.shares.window.is_some() || egui::Popup::is_any_open(&ctx);
        self.picture_window(&ctx, ui.available_rect_before_wrap());
        self.settings_window(&ctx);
        self.share_window(&ctx);
        self.live_sync(&ctx);
        self.share_sync(&ctx);
        self.top_bars(ui, &mut acts);
        self.status_bar(ui);
        // The filter's card takes the Esc that closes it.
        docks::filter(&docks::host(false)).show(&ctx, Default::default, |ui| self.filter_rows(ui));
        if !typing && !covered && theme::esc(&ctx) {
            self.picked.clear();
        }
        self.docks_ui(ui, &mut acts);
        if self.deleted.as_ref().is_some_and(|d| d.after != self.doc) {
            self.deleted = None;
        }
        let mut undo = false;
        if let Some(d) = &self.deleted {
            theme::edge_bar(ui, "board_deleted", false, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(theme::size::INSET);
                    // The button first, so a long title can't push it off the window.
                    undo = crate::theme::btn(ui, "Undo delete").on_hover_text("Bring back what was deleted (Ctrl+Z)").clicked();
                    ui.add(egui::Label::new(&d.what).truncate());
                });
            });
        }
        if undo {
            self.step_board(false);
            ctx.request_repaint();
        }
        self.live_bar(ui);
        // An undo can take a board away.
        let nb = self.doc.boards.len();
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
                    // Its own id: the panel a right click opens beside it must not change those of the cards, or their menu shuts.
                    let pane = egui::UiBuilder::new().scope_id(egui::Id::unique(("board_pane", k))).max_rect(r);
                    ui.scope_builder(pane.layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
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
                                if k == 1 && crate::theme::icon_btn(ui, "close", "Close the right side").clicked() {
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
        if let (Some(Dragged { at: (fb, id), day }), Some(pos)) = (&self.drag, pointer) {
            let (fb, id) = (*fb, *id);
            let ids = if self.pb == fb && self.picked.contains(&id) { self.picked_ids() } else { vec![id] };
            if let Some(c) = self.doc.boards.get(fb).and_then(|bd| card(bd, id)) {
                let t = if ids.len() > 1 { crate::util::text::pl(format!("{} card(s)", ids.len())) } else { c.name().to_string() };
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
                        let by = day.as_deref().and_then(days).zip(days(d)).map(|(from, to)| to - from);
                        acts.push(Act::Day { b: fb, ids, day: d.clone(), by });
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
        self.flush_undo(&ctx);
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.doc == Doc::default() {
            return vec![];
        }
        let mut v = self.all_entries();
        v.push((
            "view.json".into(),
            serde_json::to_vec(&Open { open: self.open.clone(), active: self.active, split: self.split }).unwrap_or_default(),
        ));
        v
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let mut doc = match e.get("boards.json").and_then(|b| crate::project::parse::<Doc>(b)) {
            Some(d) => d,
            None => e.get("board.json").and_then(|b| crate::project::parse::<Legacy>(b)).map(migrate).unwrap_or_default(),
        };
        repair(&mut doc);
        let changes = self.past.changes() + 1;
        *self = Board { doc, ..Board::fresh() };
        self.load_pictures(e);
        self.past = undo::Past::new(&self.doc, changes);
        if let Some(o) = e.get("view.json").and_then(|b| serde_json::from_slice::<Open>(b).ok()) {
            self.open = o.open;
            self.active = o.active;
            self.split = o.split;
        }
        self.settle();
    }
    /// Saved while Kiln closes, the tab is not drawn again to hear of its file.
    fn after_save(&mut self, _cx: &mut TabCtx) {
        self.share_file(crate::modules::project_path());
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let changes = self.past.changes() + 1;
        *self = Board::fresh();
        self.past = undo::Past::new(&self.doc, changes);
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.past.changes())
    }
    fn open_path_active(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        let ext = p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
        if matches!(ext.as_str(), "csv" | "tsv") {
            let name = p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Imported".into());
            let Ok(bytes) = std::fs::read(p) else { return false };
            let text = table::text_of(&bytes);
            let sep = if ext == "tsv" { '\t' } else { table::separator(&text) };
            let done = self.import_csv(&text, sep, &name);
            self.note_changes();
            return done;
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
        self.note_changes();
        true
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/board/tabs/board/tests.rs"]
mod tests;
