use crate::ui::canvas2d;
use crate::ui::files::Asker;
use crate::ui::history::{Snapshot, Steps};
use crate::{
    modules::{Tab, TabCtx, UndoNext},
    theme,
};
use eframe::egui::{self, Pos2, Rect, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub(crate) mod actions;
mod board;
mod coming;
mod docks;
mod export;
mod pictures;
mod props;
mod pur;
mod tools;

use pictures::{Packed, Pictures};
use tools::{Drawing, Tool};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Item {
    id: u32,
    x: f32,
    y: f32,
    scale: f32,
    turn: u8,
    flip: bool,
    grey: bool,
    opacity: f32,
    locked: bool,
    text: String,
    w: u32,
    h: u32,
    angle: f32,
    crop: [f32; 4],
    stretch: f32,
    comment: String,
    /// A picture's file name, for the list.
    name: String,
    /// A picture's contrast, -100 to 100.
    contrast: f32,
    /// Words without paper (the Text tool).
    bare: bool,
    /// An arrow or a freehand line.
    drawing: Option<Drawing>,
    tags: String,
    /// Where a picture came from: a file, a link or the clipboard.
    source: String,
    /// A picture's file. None for a picture means that it was missing when the board was opened.
    #[serde(skip)]
    file: Option<Packed>,
}
impl Default for Item {
    fn default() -> Self {
        Item {
            id: 0,
            x: 0.0,
            y: 0.0,
            scale: 1.0,
            turn: 0,
            flip: false,
            grey: false,
            opacity: 1.0,
            locked: false,
            text: String::new(),
            w: 0,
            h: 0,
            angle: 0.0,
            crop: [0.0, 0.0, 1.0, 1.0],
            stretch: 1.0,
            comment: String::new(),
            name: String::new(),
            contrast: 0.0,
            bare: false,
            drawing: None,
            tags: String::new(),
            source: String::new(),
            file: None,
        }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
struct Doc {
    items: Vec<Item>,
    next: u32,
    picks: Vec<[u8; 3]>,
}
/// How many steps undo keeps, and how much the pictures that only they still hold may take.
const STEPS: usize = 200;
const STEP_BYTES: usize = 512 << 20;

pub struct RefBoard {
    doc: Doc,
    /// The board of the last frame, to notice a change, and of the last undo step, to make the next one from.
    seen: Doc,
    kept: Doc,
    steps: Steps<Doc>,
    rev: u64,
    pictures: Pictures,
    pan: Vec2,
    zoom: f32,
    /// Where the board stood on the screen in the last frame, and the pointer on the board.
    view: Option<Rect>,
    pointer: Option<Pos2>,
    sel: Option<u32>,
    drag: Option<board::Drag>,
    filter: String,
    editing: Option<u32>,
    /// The note being written was just opened: its text takes the keys.
    focus_note: bool,
    /// A note added since the last frame: it takes the height of its text when it is first drawn.
    new_note: Option<u32>,
    todo: Vec<&'static str>,
    tool: Tool,
    /// The points of the line being drawn, on the board.
    stroke: Vec<Pos2>,
    export: export::Options,
    coming: Vec<coming::Coming>,
    /// Files dropped since the last frame: they are placed together.
    dropped: Vec<std::path::PathBuf>,
    /// A PureRef board waiting for an answer about its linked pictures.
    asking: Option<Box<coming::PurBoard>>,
    asker: Asker,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(RefBoard::fresh())
}

/// The size of a note at scale 1 and stretch 1, on the board.
const NOTE_SIZE: Vec2 = vec2(220.0, 90.0);
/// A new note is this much of `NOTE_SIZE` high: one line. It grows with its text.
const NEW_NOTE: f32 = 0.4;
/// The room around a note's text, and the text's size, at scale 1.
const NOTE_PAD: f32 = 8.0;
const NOTE_TEXT: f32 = 15.0;
/// The room between two things in a grid.
const GAP: f32 = 24.0;
/// How far the board zooms.
const ZOOM: std::ops::RangeInclusive<f32> = 0.05..=8.0;

impl Item {
    fn is_note(&self) -> bool {
        self.w == 0 && self.drawing.is_none()
    }
    /// Makes a note high enough for `text` of this height (at scale 1). It never shrinks: the user may have wanted the room.
    fn grow(&mut self, text: f32) {
        self.stretch = self.stretch.max((text + 2.0 * NOTE_PAD) / NOTE_SIZE.y);
    }
    /// A picture turns by its pixels, so its box stays upright; a note turns as a whole.
    fn quarter_turn(&mut self) {
        if self.is_picture() {
            self.turn = (self.turn + 1) % 4;
        } else {
            self.angle = (self.angle + 90.0) % 360.0;
        }
    }
    fn size(&self) -> Vec2 {
        let (w, h) = match &self.drawing {
            Some(d) => (d.size[0], d.size[1]),
            None if self.is_note() => (NOTE_SIZE.x, NOTE_SIZE.y),
            None => (self.w as f32, self.h as f32),
        };
        let (cw, ch) = ((self.crop[2] - self.crop[0]).max(0.01), (self.crop[3] - self.crop[1]).max(0.01));
        let mut s = vec2(w * cw, h * ch) * self.scale;
        s.y *= self.stretch;
        // A note turns with its angle, text and all.
        if self.turn % 2 == 1 && self.is_picture() { vec2(s.y, s.x) } else { s }
    }
    fn rect(&self) -> Rect {
        Rect::from_min_size(pos2(self.x, self.y), self.size())
    }
}
impl RefBoard {
    fn fresh() -> RefBoard {
        RefBoard {
            doc: Doc::default(),
            seen: Doc::default(),
            kept: Doc::default(),
            steps: Steps::new(STEPS, STEP_BYTES),
            rev: 0,
            pictures: Pictures::default(),
            pan: vec2(40.0, 40.0),
            zoom: 1.0,
            view: None,
            pointer: None,
            sel: None,
            drag: None,
            filter: String::new(),
            editing: None,
            focus_note: false,
            new_note: None,
            todo: vec![],
            tool: Tool::Select,
            stroke: vec![],
            export: export::Options::default(),
            coming: vec![],
            dropped: vec![],
            asking: None,
            asker: Asker::default(),
        }
    }
    fn to_screen(&self, org: Pos2, p: Pos2) -> Pos2 {
        org + self.pan + p.to_vec2() * self.zoom
    }
    fn to_board(&self, org: Pos2, p: Pos2) -> Pos2 {
        ((p - org - self.pan) / self.zoom).to_pos2()
    }
    fn note(&mut self, text: &str, at: Pos2) -> u32 {
        self.doc.next += 1;
        let id = self.doc.next;
        self.new_note = Some(id);
        let mut it = Item { id, text: text.to_string(), stretch: NEW_NOTE, ..Item::default() };
        let size = it.size();
        (it.x, it.y) = (at.x - size.x / 2.0, at.y - size.y / 2.0);
        self.doc.items.push(it);
        self.sel = Some(id);
        id
    }
    fn edit(&mut self, id: u32) {
        self.editing = Some(id);
        self.focus_note = true;
    }
    /// Gives the note being written, and one just added, the height its text needs.
    fn grow_notes(&mut self, ui: &egui::Ui) {
        for id in [self.editing, self.new_note.take()].into_iter().flatten() {
            if let Some(it) = self.doc.items.iter_mut().find(|i| i.id == id && i.is_note()) {
                let font = egui::FontId::proportional(NOTE_TEXT);
                let text = ui.painter().layout(it.text.clone(), font, theme::PAPER_TEXT, NOTE_SIZE.x - 2.0 * NOTE_PAD);
                it.grow(text.size().y);
            }
        }
    }
    /// The text field over the note being written.
    fn note_editor(&mut self, ui: &mut egui::Ui, org: Pos2) {
        let Some(k) = self.editing.and_then(|id| self.doc.items.iter().position(|i| i.id == id)) else { return };
        let z = self.zoom * self.doc.items[k].scale;
        let board = self.doc.items[k].rect();
        let r = Rect::from_min_max(self.to_screen(org, board.min), self.to_screen(org, board.max)).shrink(NOTE_PAD * z);
        let it = &mut self.doc.items[k];
        let field = crate::theme::kit::TextEdit::multiline(&mut it.text)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .desired_rows(1)
            .text_color(if it.bare { theme::TEXT } else { theme::PAPER_TEXT })
            .font(egui::FontId::proportional(NOTE_TEXT * z));
        let field = ui.put(r, field);
        if std::mem::take(&mut self.focus_note) {
            field.request_focus();
        }
        // Esc or a press elsewhere: from then on the keys are the board's again.
        if field.lost_focus() {
            self.editing = None;
        }
    }
    /// The commands of one item. Its settings (greyscale, lock, opacity) are in Properties.
    fn item_menu(&mut self, ui: &mut egui::Ui, k: usize) {
        let (note, picture) = (self.doc.items[k].is_note(), self.doc.items[k].is_picture());
        let rows: [(&str, &crate::ui::actions::Action, bool); 6] = [
            ("edit", &actions::EDIT, note),
            ("mirror", &actions::FLIP, picture),
            ("rotate", &actions::TURN, true),
            ("up", &actions::FRONT, true),
            ("down", &actions::BACK, true),
            ("delete", &actions::DELETE, true),
        ];
        for (icon, action, _) in rows.iter().filter(|r| r.2) {
            if [actions::FRONT.id, actions::DELETE.id].contains(&action.id) {
                ui.separator();
            }
            if actions::row(ui, icon, action).clicked() {
                self.todo.push(action.id);
                ui.close();
            }
        }
    }
    /// The menu of the empty board: a paste has no button elsewhere.
    fn board_menu(&mut self, ui: &mut egui::Ui) {
        let keys = crate::ui::keymap::reserved_label("paste").unwrap_or_default();
        if crate::ui::menu::item(ui, "paste", &format!("Paste  {keys}")).clicked() {
            self.todo.push(actions::PASTE.id);
            ui.close();
        }
    }
    /// Zooms to `zoom` and keeps the point `at` (from the board's corner) where it is.
    fn zoom_to(&mut self, zoom: f32, at: Vec2) {
        let z = zoom.max(*ZOOM.start()).min(*ZOOM.end());
        self.pan = canvas2d::zoom_about(self.pan, at, self.zoom, z);
        self.zoom = z;
    }
    fn run(&mut self, what: &str, ctx: &egui::Context, view: Rect) {
        if let Some(tool) = tools::tool_of(what) {
            self.set_tool(tool);
        }
        let sel = self.sel.and_then(|id| self.doc.items.iter().position(|i| i.id == id));
        match what {
            "import" => crate::ui::files::pick_many(&self.asker.key("ref_import"), || {
                crate::ui::files::Dialog::new()
                    .set_title("Add pictures to the board")
                    .add_filter("Pictures and PureRef boards", &[crate::imgfmt::EXTS.as_slice(), &["pur"]].concat())
            }),
            "paste" => self.paste(),
            "export" => crate::ui::export_card::open(ctx, actions::TAB),
            "note" => {
                let id = self.note("", self.to_board(view.min, view.center()));
                self.edit(id);
            }
            "edit" => {
                if let Some(id) = sel.map(|k| &self.doc.items[k]).filter(|i| i.is_note()).map(|i| i.id) {
                    self.edit(id);
                }
            }
            "zoom_in" => self.zoom_to(self.zoom * canvas2d::ZOOM_STEP, view.size() / 2.0),
            "zoom_out" => self.zoom_to(self.zoom / canvas2d::ZOOM_STEP, view.size() / 2.0),
            "actual_size" => self.zoom_to(1.0, view.size() / 2.0),
            "fit" => {
                let all = self.doc.items.iter().map(|i| i.rect()).reduce(|a, b| a.union(b));
                if let Some(b) = all {
                    self.zoom = ((view.width() - 60.0) / b.width()).min((view.height() - 60.0) / b.height()).clamp(0.05, 4.0);
                    self.pan = view.size() * 0.5 - b.center().to_vec2() * self.zoom;
                }
            }
            "arrange" => {
                // Drawings are marks over the rest, not things of their own to line up.
                let loose = |i: &&mut Item| !i.is_drawing() && !i.locked;
                let mut loose: Vec<&mut Item> = self.doc.items.iter_mut().filter(loose).collect();
                let places = grid(&loose.iter().map(|i| i.size()).collect::<Vec<_>>());
                for (it, p) in loose.iter_mut().zip(places) {
                    (it.x, it.y) = (p.x, p.y);
                }
                self.todo.push("fit");
            }
            "flip" => {
                if let Some(k) = sel.filter(|k| self.doc.items[*k].is_picture()) {
                    self.doc.items[k].mirror(false);
                }
            }
            "turn" => {
                if let Some(k) = sel.filter(|k| !self.doc.items[*k].locked) {
                    self.doc.items[k].quarter_turn();
                }
            }
            "grey" => {
                if let Some(k) = sel.filter(|k| self.doc.items[*k].is_picture()) {
                    self.doc.items[k].grey ^= true;
                }
            }
            "lock" => {
                if let Some(k) = sel {
                    self.doc.items[k].locked ^= true;
                }
            }
            "front" => {
                if let Some(k) = sel {
                    let it = self.doc.items.remove(k);
                    self.doc.items.push(it);
                }
            }
            "back" => {
                if let Some(k) = sel {
                    let it = self.doc.items.remove(k);
                    self.doc.items.insert(0, it);
                }
            }
            "delete" => {
                if let Some(k) = sel {
                    self.doc.items.remove(k);
                    self.sel = None;
                }
            }
            "ontop" => set_on_top(ctx, !on_top(ctx)),
            _ => {}
        }
    }
}
/// Where a picture lies in the saved file. The name says .png whatever the kind of picture: older versions of Kiln look
/// for it, and all of them go by what is in it.
fn picture_entry(id: u32) -> String {
    format!("img/{id}.png")
}

/// Places for boxes of these sizes, side by side in about as many rows as columns.
fn grid(sizes: &[Vec2]) -> Vec<Vec2> {
    let columns = (sizes.len() as f32).sqrt().ceil().max(1.0) as usize;
    let (mut at, mut row) = (Vec2::ZERO, 0.0f32);
    let place = |(k, size): (usize, &Vec2)| {
        if k > 0 && k % columns == 0 {
            at = vec2(0.0, at.y + row + GAP);
            row = 0.0;
        }
        let here = at;
        at.x += size.x + GAP;
        row = row.max(size.y);
        here
    };
    sizes.iter().enumerate().map(place).collect()
}

/// Whether the window stays above others. It is the window's, not one board's, so every open board shows the same.
fn on_top(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(egui::Id::new("ref_on_top")).unwrap_or(false))
}
fn set_on_top(ctx: &egui::Context, on: bool) {
    if on != on_top(ctx) {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("ref_on_top"), on));
        let level = if on { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
    }
}

/// What changed between two boards, for "Undo ...".
fn step_name(before: &Doc, after: &Doc) -> &'static str {
    let new = |a: &Doc, b: &Doc| b.items.iter().find(|i| a.items.iter().all(|o| o.id != i.id)).map(docks::kind);
    match (new(before, after), new(after, before)) {
        (Some("Picture"), _) => return "add picture",
        (Some("Drawing"), _) => return "draw",
        (Some(_), _) => return "add note",
        (None, Some(_)) => return "remove",
        (None, None) => {}
    }
    if before.items == after.items {
        return "palette";
    }
    let changed = |same: fn(&Item, &Item) -> bool| {
        let old: HashMap<u32, &Item> = before.items.iter().map(|i| (i.id, i)).collect();
        after.items.iter().all(|i| old.get(&i.id).is_some_and(|o| same(o, i)))
    };
    if changed(|a, b| a == b) {
        "change order"
    } else if changed(|a, b| Item { x: b.x, y: b.y, ..a.clone() } == *b) {
        "move"
    } else if changed(|a, b| Item { text: b.text.clone(), stretch: b.stretch, ..a.clone() } == *b) {
        "write"
    } else {
        "change"
    }
}

impl RefBoard {
    /// Counts a change since the last frame, so that the file is known to be unsaved at once.
    fn notice_change(&mut self) {
        if self.doc != self.seen {
            self.rev += 1;
            self.seen = self.doc.clone();
        }
    }
    /// Makes one undo step of all that changed since the last one.
    fn keep_step(&mut self) {
        if self.doc == self.kept {
            return;
        }
        let name = step_name(&self.kept, &self.doc).to_string();
        let before = std::mem::replace(&mut self.kept, self.doc.clone());
        // The steps share the pictures with the board; one that left it is theirs alone.
        let left = |i: &&Item| self.doc.items.iter().all(|o| o.id != i.id);
        let pictures: usize = before.items.iter().filter(left).filter_map(|i| i.file.as_ref()).map(|f| f.bytes().len()).sum();
        let lines: usize = self.doc.items.iter().filter_map(|i| i.drawing.as_ref()).map(|d| d.points.len() * 8).sum();
        let size = self.doc.items.len() * std::mem::size_of::<Item>() + lines + pictures / 2;
        self.steps.record(Snapshot { name, before, after: self.doc.clone(), size });
    }
    /// What is done to the whole board; the view at the right.
    fn bar(&mut self, ui: &mut egui::Ui) {
        let want = std::cell::RefCell::new(vec![]);
        let push = |a: &crate::ui::actions::Action| want.borrow_mut().push(a.id);
        let (on_top, zoom, some) = (on_top(ui.ctx()), self.zoom, !self.doc.items.is_empty());
        theme::module_bar(
            ui,
            "ref_bar",
            |ui| {
                // The empty board has this button in its middle.
                if some && theme::quiet_button(ui, actions::IMPORT.label, "Dropping files on the window works too").clicked() {
                    push(&actions::IMPORT);
                }
                if theme::icon_btn_if(ui, some, "grid", &actions::tip(&actions::ARRANGE)).clicked() {
                    push(&actions::ARRANGE);
                }
            },
            |ui| {
                let tips = [&actions::ZOOM_IN, &actions::ZOOM_OUT, &actions::ACTUAL_SIZE, &actions::FIT].map(actions::tip);
                match canvas2d::zoom_buttons(ui, zoom, some, tips.each_ref().map(String::as_str)) {
                    Some(canvas2d::Zoom::In) => push(&actions::ZOOM_IN),
                    Some(canvas2d::Zoom::Out) => push(&actions::ZOOM_OUT),
                    Some(canvas2d::Zoom::Actual) => push(&actions::ACTUAL_SIZE),
                    Some(canvas2d::Zoom::Fit) => push(&actions::FIT),
                    None => {}
                }
                ui.separator();
                docks::show_menu(ui);
                let mut top = on_top;
                if theme::icon_toggle(ui, &mut top, "pin", "Keep Kiln above other windows, over the program you draw in").clicked() {
                    push(&actions::ON_TOP);
                }
            },
        );
        self.todo.extend(want.into_inner());
    }
}
impl Tab for RefBoard {
    fn undo_step(&mut self, redo: bool) -> bool {
        // A note being written undoes its own typing.
        if self.editing.is_some() {
            return false;
        }
        self.keep_step();
        if redo {
            self.steps.redo(&mut self.doc)
        } else {
            self.steps.undo(&mut self.doc)
        };
        self.kept = self.doc.clone();
        self.sel = self.sel.filter(|id| self.doc.items.iter().any(|i| i.id == *id));
        self.drag = None;
        self.notice_change();
        true
    }
    fn undo_next(&self, redo: bool) -> UndoNext {
        let unkept = (self.doc != self.kept).then(|| step_name(&self.kept, &self.doc));
        let name = if redo { self.steps.redo_name().filter(|_| unkept.is_none()) } else { unkept.or(self.steps.undo_name()) };
        name.map_or(UndoNext::Nothing, |n| UndoNext::Step(n.to_string()))
    }
    fn on_hide(&mut self, ctx: &egui::Context) {
        set_on_top(ctx, false);
    }
    fn id(&self) -> &'static str {
        actions::TAB
    }
    fn run(&mut self, action: &crate::ui::actions::Action, _cx: &mut TabCtx) {
        self.todo.push(action.id);
    }
    fn bar_end(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.export_card(ui);
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        if let Some(paths) = crate::ui::files::take_many(&self.asker.key("ref_import")) {
            self.add_files(paths, None);
        }
        let dropped = std::mem::take(&mut self.dropped);
        self.add_files(dropped, self.pointer);
        self.receive();
        if let Some(redo) = crate::ui::history::keys(&ctx) {
            self.undo_step(redo);
        }
        self.ask_about_links(&ctx);
        crate::ui::open_items::files(ui, "image");
        self.bar(ui);
        self.status_bar(ui);
        self.tool_column(ui);
        self.docks_ui(ui);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND)).show(ui, |ui| self.board_ui(ui));
        self.notice_change();
        // One step for a whole drag, and for a text once it is left.
        if !ctx.input(|i| i.pointer.any_down()) && !ctx.text_edit_focused() {
            self.keep_step();
        }
    }
    fn open_path_active(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        let ours = |e: &str| crate::imgfmt::is_ext(e) || e.eq_ignore_ascii_case("pur");
        let ours = p.extension().and_then(|e| e.to_str()).is_some_and(ours);
        if ours {
            self.dropped.push(p.to_path_buf());
        }
        ours
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.doc == Doc::default() {
            return vec![];
        }
        let mut out = vec![("board.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())];
        for it in &self.doc.items {
            if let Some(file) = &it.file {
                out.push((picture_entry(it.id), file.bytes().to_vec()));
            }
        }
        out
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = RefBoard { rev, ..RefBoard::fresh() };
        self.doc = e.get("board.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        let mut unreadable = 0;
        for it in self.doc.items.iter_mut().filter(|i| i.is_picture()) {
            // Kept as it is, readable or not: the next save must not lose it.
            it.file = e.get(&picture_entry(it.id)).map(|b| Packed::new(b.clone()));
            unreadable += usize::from(it.file.as_ref().is_none_or(|f| crate::imgfmt::size_of(f.bytes()).is_none()));
        }
        if unreadable > 0 {
            crate::project::note_damage(crate::util::text::pl(format!("{unreadable} picture(s) on the Ref board cannot be read")));
        }
        self.kept = self.doc.clone();
        self.seen = self.doc.clone();
        self.todo.push("fit");
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        for (w, h, a, b) in [(320u32, 220u32, [190u8, 120, 70], [60u8, 70, 110]), (220, 300, [90, 140, 90], [230, 210, 160])] {
            let px: Vec<u8> = (0..w * h)
                .flat_map(|i| {
                    let t = (i % w) as f32 / w as f32 * 0.6 + (i / w) as f32 / h as f32 * 0.4;
                    [0, 1, 2].map(|k| (a[k] as f32 * (1.0 - t) + b[k] as f32 * t) as u8).into_iter().chain([255])
                })
                .collect();
            let png = crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8).unwrap_or_default();
            self.place(coming::New::read(png, String::new(), String::new()).into_iter().collect(), None);
        }
        self.doc.picks = vec![[190, 120, 70], [60, 70, 110]];
        self.sel = self.doc.items.first().map(|i| i.id);
        self.todo.push("fit");
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = RefBoard { rev, ..RefBoard::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
}
#[cfg(test)]
#[path = "../../../../tests/unit/modules/refboard/tabs/refboard/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/modules/refboard/tabs/refboard/pur_tests.rs"]
mod pur_tests;
