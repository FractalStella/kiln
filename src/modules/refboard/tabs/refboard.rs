use crate::ui::canvas2d;
use crate::util::picture_link::{Link, picture_link};
use crate::{
    modules::{Level, Tab, TabCtx, notify},
    theme,
};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

pub(crate) mod actions;
mod docks;
mod export;
mod props;
mod pur;
mod tools;

use tools::{Drawing, LINE_W, Tool, adjusted, turned};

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
struct Pic {
    rgba: Arc<Vec<u8>>,
    png: Arc<Vec<u8>>,
    /// The texture, with the greyscale and contrast it was made with.
    tex: Option<((bool, i32), egui::TextureHandle)>,
    /// The colours it is mostly made of, once asked for.
    colours: Option<Vec<[u8; 3]>>,
}

pub struct RefBoard {
    doc: Doc,
    seen: Doc,
    rev: u64,
    pics: HashMap<u32, Pic>,
    pan: Vec2,
    zoom: f32,
    sel: Option<u32>,
    drag: Option<(u32, bool, Pos2)>,
    on_top: bool,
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
    loading: Vec<std::sync::mpsc::Receiver<anyhow::Result<(Fetched, String)>>>,
}
type Fetched = (u32, u32, Vec<u8>, Vec<u8>);
fn decoded(bytes: Vec<u8>) -> anyhow::Result<Fetched> {
    let Some((w, h, px)) = crate::imgfmt::decode_rgba(&bytes) else {
        return Err(anyhow::anyhow!("That link is not a picture Kiln can read. On a web page, use Copy Image rather than Copy Link"));
    };
    let png = crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8)?;
    Ok((w, h, px, png))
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
            rev: 0,
            pics: HashMap::new(),
            pan: vec2(40.0, 40.0),
            zoom: 1.0,
            sel: None,
            drag: None,
            on_top: false,
            filter: String::new(),
            editing: None,
            focus_note: false,
            new_note: None,
            todo: vec![],
            tool: Tool::Select,
            stroke: vec![],
            export: export::Options::default(),
            loading: vec![],
        }
    }
    fn to_screen(&self, org: Pos2, p: Pos2) -> Pos2 {
        org + self.pan + p.to_vec2() * self.zoom
    }
    fn to_board(&self, org: Pos2, p: Pos2) -> Pos2 {
        ((p - org - self.pan) / self.zoom).to_pos2()
    }
    fn add_picture(&mut self, w: u32, h: u32, rgba: Vec<u8>, png: Vec<u8>) {
        let png = if png.is_empty() { crate::imgfmt::png(w, h, &rgba, image::ExtendedColorType::Rgba8).unwrap_or_default() } else { png };
        self.doc.next += 1;
        let id = self.doc.next;
        let right = self.doc.items.iter().map(|i| i.rect().right()).fold(0.0f32, f32::max);
        let scale = (420.0 / w.max(h) as f32).min(1.0);
        self.doc.items.push(Item { id, x: right + 24.0, y: 0.0, scale, w, h, ..Item::default() });
        self.pics.insert(id, Pic { rgba: Arc::new(rgba), png: Arc::new(png), tex: None, colours: None });
        self.sel = Some(id);
    }
    fn add_pur(&mut self, p: &std::path::Path) -> bool {
        use rayon::prelude::*;
        let board = match std::fs::read(p).map_err(anyhow::Error::from).and_then(|b| pur::read(&b, p.parent())) {
            Ok(b) => b,
            Err(e) => {
                notify(Level::Warn, format!("{}: {e}", p.display()));
                return false;
            }
        };
        let decoded: Vec<Option<(u32, u32, Arc<Vec<u8>>, Arc<Vec<u8>>)>> = board
            .pictures
            .par_iter()
            .map(|pic| crate::imgfmt::decode_rgba(&pic.bytes).map(|(w, h, px)| (w, h, Arc::new(px), Arc::new(pic.bytes.clone()))))
            .collect();
        let (mut left, mut top) = (f32::MAX, f32::MAX);
        for it in &board.placed {
            left = left.min((it.center[0] - it.size[0] / 2.0) as f32);
            top = top.min((it.center[1] - it.size[1] / 2.0) as f32);
        }
        let right = self.doc.items.iter().map(|i| i.rect().right()).fold(f32::MIN, f32::max);
        let shift = if self.doc.items.is_empty() { vec2(0.0, 0.0) } else { vec2(right + 60.0 - left, -top) };
        let (mut pictures, mut notes, mut unreadable) = (0usize, 0usize, 0usize);
        for it in &board.placed {
            self.doc.next += 1;
            let id = self.doc.next;
            let mut item = Item {
                id,
                angle: it.angle as f32,
                flip: it.flip,
                grey: it.grey,
                opacity: it.opacity.clamp(0.05, 1.0) as f32,
                locked: it.locked,
                comment: it.comment.clone(),
                name: it.name.clone(),
                ..Item::default()
            };
            let size = vec2(it.size[0] as f32, it.size[1] as f32);
            let centre = pos2(it.center[0] as f32, it.center[1] as f32) + shift;
            item.x = centre.x - size.x / 2.0;
            item.y = centre.y - size.y / 2.0;
            if let Some(text) = &it.note {
                item.text = text.clone();
                item.scale = (size.x / NOTE_SIZE.x).max(0.05);
                item.stretch = (size.y / NOTE_SIZE.y / item.scale).max(0.05);
                self.doc.items.push(item);
                notes += 1;
                continue;
            }
            let Some((w, h, px, bytes)) = it.picture.and_then(|k| decoded[k].clone()) else {
                self.doc.next -= 1;
                unreadable += 1;
                continue;
            };
            item.w = w;
            item.h = h;
            item.crop = it.crop.map(|c| c as f32);
            let visible = vec2(w as f32 * (item.crop[2] - item.crop[0]), h as f32 * (item.crop[3] - item.crop[1]));
            item.scale = (size.x / visible.x.max(1.0)).max(0.001);
            item.stretch = (size.y / visible.y.max(1.0) / item.scale).max(0.01);
            item.source = p.display().to_string();
            self.pics.insert(id, Pic { rgba: px, png: bytes, tex: None, colours: None });
            self.doc.items.push(item);
            pictures += 1;
        }
        self.todo.push("fit");
        let mut said = format!("Opened {pictures} picture(s)");
        if notes > 0 {
            said.push_str(&format!(" and {notes} note(s)"));
        }
        said.push_str(" from the PureRef board");
        let skipped = board.missing + unreadable;
        if skipped > 0 {
            said.push_str(&format!(". {skipped} picture(s) could not be loaded (linked files that are gone, or formats Kiln cannot read)"));
        }
        if board.drawings > 0 {
            said.push_str(&format!(". {} drawing(s) were left out: Kiln does not read them", board.drawings));
        }
        notify(if skipped > 0 || board.drawings > 0 { Level::Warn } else { Level::Success }, said);
        pictures + notes > 0
    }
    fn add_file(&mut self, p: &std::path::Path) -> bool {
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pur")) {
            return self.add_pur(p);
        }
        match std::fs::read(p).ok().and_then(|b| crate::imgfmt::decode_rgba(&b).map(|d| (d, b))) {
            Some(((w, h, px), b)) => {
                let png = if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) {
                    b
                } else {
                    crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8).unwrap_or_default()
                };
                self.add_picture(w, h, px, png);
                if let (Some(it), Some(name)) = (self.doc.items.last_mut(), p.file_name()) {
                    it.name = name.to_string_lossy().into_owned();
                    it.source = p.display().to_string();
                }
                true
            }
            None => {
                notify(Level::Warn, format!("{} is not a picture Kiln can read", p.display()));
                false
            }
        }
    }
    fn paste(&mut self) {
        match arboard::Clipboard::new().and_then(|mut c| c.get_image()) {
            Ok(img) => {
                let (w, h) = (img.width as u32, img.height as u32);
                let px = img.bytes.into_owned();
                let png = crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8).unwrap_or_default();
                self.add_picture(w, h, px, png);
                self.came_from("The clipboard");
            }
            Err(_) => match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                Ok(text) if !text.trim().is_empty() => self.paste_text(&text),
                _ => notify(Level::Info, "There is nothing to paste. Copy an image, a picture link or some text first"),
            },
        }
    }
    /// Says where the picture just added came from.
    fn came_from(&mut self, source: &str) {
        if let Some(it) = self.doc.items.last_mut() {
            it.source = source.to_string();
        }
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
    fn paste_text(&mut self, text: &str) {
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = crate::ui::files::ctx();
        match picture_link(text) {
            Some(Link::File(path)) => {
                self.add_file(&path);
            }
            Some(Link::Data(data)) => match decoded(crate::util::text::unb64_lossy(data.trim())) {
                Ok((w, h, px, png)) => {
                    self.add_picture(w, h, px, png);
                    self.came_from("Pasted picture data");
                }
                Err(e) => notify(Level::Warn, format!("{e:#}")),
            },
            Some(Link::Web(url)) => {
                notify(Level::Info, "Fetching the picture…");
                std::thread::spawn(move || {
                    let got = crate::util::picture_link::fetch(&url).and_then(decoded).map(|got| (got, url));
                    let _ = tx.send(got);
                    if let Some(c) = wake {
                        c.request_repaint();
                    }
                });
                self.loading.push(rx);
            }
            None => {
                let at = pos2(0.0, self.doc.items.iter().map(|i| i.rect().bottom()).fold(0.0f32, f32::max) + 70.0);
                self.note(text.trim(), at);
            }
        }
    }
    fn receive(&mut self) {
        let mut done = vec![];
        self.loading.retain(|rx| match rx.try_recv() {
            Ok(r) => {
                done.push(r);
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(_) => false,
        });
        for result in done {
            match result {
                Ok(((w, h, px, png), url)) => {
                    self.add_picture(w, h, px, png);
                    self.came_from(&url);
                }
                Err(e) => notify(Level::Warn, format!("{e:#}")),
            }
        }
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
    fn sample(&self, it: &Item, at: Pos2) -> Option<[u8; 3]> {
        let pic = self.pics.get(&it.id)?;
        let r = it.rect();
        let (sn, cs) = it.angle.to_radians().sin_cos();
        let mid = r.center();
        let at = mid + vec2((at.x - mid.x) * cs + (at.y - mid.y) * sn, -(at.x - mid.x) * sn + (at.y - mid.y) * cs);
        if !r.contains(at) {
            return None;
        }
        let (mut u, mut v) = ((at.x - r.left()) / r.width(), (at.y - r.top()) / r.height());
        for _ in 0..it.turn % 4 {
            (u, v) = (v, 1.0 - u);
        }
        if it.flip {
            u = 1.0 - u;
        }
        (u, v) = (it.crop[0] + u * (it.crop[2] - it.crop[0]), it.crop[1] + v * (it.crop[3] - it.crop[1]));
        let (x, y) = (((u * it.w as f32) as u32).min(it.w - 1), ((v * it.h as f32) as u32).min(it.h - 1));
        let i = ((y * it.w + x) * 4) as usize;
        pic.rgba.get(i..i + 3).map(|c| [c[0], c[1], c[2]])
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
            "import" => crate::ui::files::pick_many("ref_import", || {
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
                let placed = self.doc.items.iter().filter(|i| !i.is_drawing()).count();
                let cols = (placed as f32).sqrt().ceil().max(1.0) as usize;
                let (mut x, mut y, mut row_h) = (0.0f32, 0.0f32, 0.0f32);
                for (k, it) in self.doc.items.iter_mut().filter(|i| !i.is_drawing()).enumerate() {
                    if k > 0 && k % cols == 0 {
                        x = 0.0;
                        y += row_h + 24.0;
                        row_h = 0.0;
                    }
                    it.x = x;
                    it.y = y;
                    let s = it.size();
                    x += s.x + 24.0;
                    row_h = row_h.max(s.y);
                }
                self.todo.push("fit");
            }
            "flip" => {
                if let Some(k) = sel.filter(|k| !self.doc.items[*k].is_drawing()) {
                    self.doc.items[k].mirror(false);
                }
            }
            "turn" => {
                if let Some(k) = sel {
                    self.doc.items[k].quarter_turn();
                }
            }
            "grey" => {
                if let Some(k) = sel {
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
                    let it = self.doc.items.remove(k);
                    self.pics.remove(&it.id);
                    self.sel = None;
                }
            }
            "ontop" => {
                self.on_top = !self.on_top;
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.on_top {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                }));
            }
            _ => {}
        }
    }
}
impl RefBoard {
    /// What is done to the whole board; the view at the right.
    fn bar(&mut self, ui: &mut egui::Ui) {
        let want = std::cell::RefCell::new(vec![]);
        let push = |a: &crate::ui::actions::Action| want.borrow_mut().push(a.id);
        let (on_top, zoom, some) = (self.on_top, self.zoom, !self.doc.items.is_empty());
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
    fn shell_undo(&self) -> bool {
        true
    }
    fn undo_restore(&mut self, e: &HashMap<String, Vec<u8>>, cx: &mut TabCtx) {
        let (pan, zoom, sel, top) = (self.pan, self.zoom, self.sel, self.on_top);
        self.load_entries(e, cx);
        self.todo.retain(|t| *t != "fit");
        self.pan = pan;
        self.zoom = zoom;
        self.sel = sel.filter(|id| self.doc.items.iter().any(|i| i.id == *id));
        self.on_top = top;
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
        if let Some(paths) = crate::ui::files::take_many("ref_import") {
            for p in paths {
                self.add_file(&p);
            }
        }
        self.receive();
        if !self.loading.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        crate::ui::open_items::files(ui, "image");
        self.bar(ui);
        self.status_bar(ui);
        self.tool_column(ui);
        self.docks_ui(ui);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND)).show(ui, |ui| {
            let (rect, bg) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
            crate::wallpaper::solid(ui, rect, crate::wallpaper::Solid::Canvas);
            let p = ui.painter_at(rect);
            let org = rect.min;
            let step = 40.0 * self.zoom;
            if step > 8.0 {
                let off = vec2(self.pan.x.rem_euclid(step), self.pan.y.rem_euclid(step));
                let mut y = rect.top() + off.y;
                while y < rect.bottom() {
                    let mut x = rect.left() + off.x;
                    while x < rect.right() {
                        p.circle_filled(pos2(x, y), 1.0, theme::CONTROL);
                        x += step;
                    }
                    y += step;
                }
            }
            if self.doc.items.is_empty() {
                let (title, note) = ("Nothing on the board yet", "or drop files here, or paste with Ctrl+V");
                if theme::state_card(ui, rect, theme::StateKind::Empty, "paint", title, "", &[actions::IMPORT.label], note, "").is_some() {
                    self.todo.push(actions::IMPORT.id);
                }
            }
            let idle: bool = !ctx.text_edit_focused();
            let pick_key = actions::KEYS.key(actions::PICK.id);
            let (pointer, held) = ctx.input(|i| (i.pointer.hover_pos(), pick_key.is_some_and(|k| i.key_down(k)) && idle));
            let picking = held || self.tool == Tool::Pick;
            if idle && self.tool != Tool::Select && theme::esc_pressed(&ctx) {
                self.set_tool(Tool::Select);
            }
            let on_board = pointer.map(|q| self.to_board(org, q));
            let slack = 6.0 / self.zoom;
            if bg.hovered() {
                let (scroll, at) = ctx.input(|i| (i.smooth_scroll_delta.y, i.pointer.hover_pos()));
                if scroll != 0.0 {
                    if let Some(at) = at {
                        self.zoom_to(self.zoom * (1.0 + scroll * 0.0022), at - org);
                    }
                }
            }
            let mut hit: Option<(u32, bool)> = None;
            let mut hovered_comment: Option<String> = None;
            for it in &self.doc.items {
                let r = Rect::from_min_max(self.to_screen(org, it.rect().min), self.to_screen(org, it.rect().max));
                if !r.expand(r.size().max_elem()).intersects(rect) {
                    continue;
                }
                // A note is written upright.
                let angle = if self.editing == Some(it.id) { 0.0 } else { it.angle };
                let mid = r.center();
                let rotp = |q: Pos2| turned(q, mid, angle);
                let corners = [rotp(r.left_top()), rotp(r.right_top()), rotp(r.right_bottom()), rotp(r.left_bottom())];
                if it.is_drawing() {
                    let line = Stroke::new(LINE_W * it.scale * self.zoom, theme::TEXT.gamma_multiply(it.opacity));
                    for [a, b] in it.strokes() {
                        p.line_segment([rotp(r.min + a.to_vec2() * self.zoom), rotp(r.min + b.to_vec2() * self.zoom)], line);
                    }
                } else if it.is_note() {
                    if it.bare {
                    } else if angle == 0.0 {
                        p.rect_filled(r, 6.0, theme::NOTE);
                    } else {
                        p.add(egui::Shape::convex_polygon(corners.to_vec(), theme::NOTE, Stroke::NONE));
                    }
                    if self.editing != Some(it.id) {
                        let z = it.scale * self.zoom;
                        let font = egui::FontId::proportional(NOTE_TEXT * z);
                        let ink = if it.bare { theme::TEXT } else { theme::PAPER_TEXT };
                        let text = p.layout(it.text.clone(), font, ink, r.width() - 2.0 * NOTE_PAD * z);
                        let at = rotp(r.min + Vec2::splat(NOTE_PAD * z));
                        p.add(egui::epaint::TextShape::new(at, text, ink).with_angle(angle.to_radians()));
                    }
                } else if let Some(pic) = self.pics.get_mut(&it.id) {
                    let size = [it.w as usize, it.h as usize];
                    let key = (it.grey, it.contrast as i32);
                    if pic.tex.as_ref().is_none_or(|t| t.0 != key) {
                        let px = adjusted(&pic.rgba, it.grey, it.contrast);
                        let made = crate::ui::texture::upload(&ctx, format!("ref_{}", it.id), size, &px, egui::TextureOptions::LINEAR);
                        pic.tex = Some((key, made));
                    }
                    let uv = it.uvs();
                    let tint = crate::theme::NO_TINT.gamma_multiply(it.opacity);
                    let Some((_, tex)) = &pic.tex else { continue };
                    let mut mesh = egui::Mesh::with_texture(tex.id());
                    for (c, u) in corners.iter().zip(uv) {
                        mesh.vertices.push(egui::epaint::Vertex { pos: *c, uv: u, color: tint });
                    }
                    mesh.add_triangle(0, 1, 2);
                    mesh.add_triangle(0, 2, 3);
                    p.add(mesh);
                }
                if self.sel == Some(it.id) {
                    if angle == 0.0 {
                        p.rect_stroke(r.expand(2.0), 2.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Outside);
                    } else {
                        p.add(egui::Shape::closed_line(corners.to_vec(), Stroke::new(1.5, theme::ACCENT)));
                    }
                    if !it.locked {
                        p.rect_filled(Rect::from_center_size(corners[2], vec2(10.0, 10.0)), 2.0, theme::ACCENT);
                    }
                }
                if let (Some(q), Some(on_board)) = (pointer, on_board) {
                    if it.hit(on_board, slack) {
                        hit = Some((it.id, false));
                        if !it.comment.is_empty() {
                            hovered_comment = Some(it.comment.clone());
                        }
                    }
                    if self.sel == Some(it.id) && Rect::from_center_size(corners[2], vec2(16.0, 16.0)).contains(q) && !it.locked {
                        hit = Some((it.id, true));
                    }
                }
            }
            if let Some(c) = hovered_comment {
                let _ = bg.clone().on_hover_text(c);
            }
            // Before the tool works: one that made a note is Select again, and its click must not pick what lies there.
            let selecting = !picking && self.tool == Tool::Select;
            if self.tool == Tool::Hand {
                ctx.set_cursor_icon(if bg.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
                if bg.dragged() {
                    self.pan += bg.drag_delta();
                }
            } else if !picking && self.tool != Tool::Select {
                if bg.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                }
                self.make_with_tool(&bg, on_board);
                let line: Vec<Pos2> = self.stroke.iter().map(|q| self.to_screen(org, *q)).collect();
                p.add(egui::Shape::line(line, Stroke::new(LINE_W * self.zoom, theme::TEXT)));
            } else if picking {
                if let Some(q) = pointer.filter(|_| bg.hovered()) {
                    let b = self.to_board(org, q);
                    let c = self.doc.items.iter().rev().filter(|i| i.w > 0).find_map(|i| self.sample(i, b));
                    if let Some(c) = c {
                        let col = Color32::from_rgb(c[0], c[1], c[2]);
                        p.circle_filled(q + vec2(26.0, -26.0), 16.0, col);
                        p.circle_stroke(q + vec2(26.0, -26.0), 16.0, Stroke::new(2.0, theme::TEXT));
                        p.text(
                            q + vec2(46.0, -26.0),
                            egui::Align2::LEFT_CENTER,
                            format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]),
                            egui::FontId::proportional(theme::text::BODY),
                            theme::TEXT,
                        );
                        if ctx.input(|i| i.pointer.primary_clicked()) {
                            ctx.copy_text(format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]));
                            props::keep_colours(&mut self.doc.picks, &[c]);
                            notify(Level::Success, format!("Copied #{:02X}{:02X}{:02X}", c[0], c[1], c[2]));
                        }
                    }
                    ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                }
            } else if bg.drag_started() {
                self.drag = hit.and_then(|(id, corner)| {
                    self.doc.items.iter().find(|i| i.id == id && !i.locked).map(|_| (id, corner, pointer.unwrap_or_default()))
                });
                if let Some((id, _)) = hit {
                    self.sel = Some(id);
                }
            }
            if bg.dragged() && selecting {
                let d = bg.drag_delta();
                match self.drag {
                    Some((id, corner, _)) => {
                        if let Some(it) = self.doc.items.iter_mut().find(|i| i.id == id) {
                            if corner {
                                let s = it.size();
                                it.scale = (it.scale * (1.0 + (d.x + d.y) / self.zoom / (s.x + s.y).max(1.0))).clamp(0.02, 20.0);
                            } else {
                                it.x += d.x / self.zoom;
                                it.y += d.y / self.zoom;
                            }
                        }
                    }
                    None => self.pan += d,
                }
            }
            if bg.drag_stopped() {
                self.drag = None;
            }
            if bg.clicked() && selecting {
                self.sel = hit.map(|h| h.0);
                if self.editing.is_some() && self.editing != self.sel {
                    self.editing = None;
                }
            }
            if bg.double_clicked() && selecting {
                if let Some((id, _)) = hit {
                    if self.doc.items.iter().any(|i| i.id == id && i.is_note()) {
                        self.edit(id);
                    }
                }
            }
            self.grow_notes(ui);
            self.note_editor(ui, org);
            self.drop_blank_texts();
            if bg.secondary_clicked() {
                self.sel = hit.map(|h| h.0);
            }
            let k = self.sel.and_then(|id| self.doc.items.iter().position(|i| i.id == id));
            crate::ui::menu::right_click(&bg, |ui| match k {
                Some(k) => self.item_menu(ui, k),
                None => self.board_menu(ui),
            });
            // Every other key comes through `actions`; a paste reaches the board as an event.
            // Without text on the clipboard it comes as a picture, or as the bare key.
            let is_paste = |e: &egui::Event| match e {
                egui::Event::Paste(_) | egui::Event::PasteImage(_) => true,
                egui::Event::Key { key: egui::Key::V, pressed: true, modifiers, .. } => modifiers.command,
                _ => false,
            };
            if idle && self.editing.is_none() && ctx.input(|i| i.events.iter().any(is_paste)) {
                self.todo.push(actions::PASTE.id);
            }
            for t in std::mem::take(&mut self.todo) {
                self.run(t, &ctx, rect);
            }
        });
        if self.doc != self.seen {
            self.rev += 1;
            self.seen = self.doc.clone();
        }
    }
    fn open_path_active(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pur")) {
            self.add_pur(p);
            self.rev += 1;
            return true;
        }
        if p.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::imgfmt::is_ext(e)) {
            self.add_file(p);
            self.rev += 1;
            true
        } else {
            false
        }
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.doc == Doc::default() {
            return vec![];
        }
        let mut out = vec![("board.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())];
        for it in &self.doc.items {
            if let Some(p) = self.pics.get(&it.id) {
                out.push((format!("img/{}.png", it.id), p.png.to_vec()));
            }
        }
        out
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = RefBoard { rev, ..RefBoard::fresh() };
        self.doc = e.get("board.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        for it in &self.doc.items {
            if let Some(b) = e.get(&format!("img/{}.png", it.id)) {
                if let Some((_, _, px)) = crate::imgfmt::decode_rgba(b) {
                    self.pics.insert(it.id, Pic { rgba: Arc::new(px), png: Arc::new(b.clone()), tex: None, colours: None });
                }
            }
        }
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
            self.add_picture(w, h, px, vec![]);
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
